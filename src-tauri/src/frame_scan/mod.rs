use super::*;
use crate::win_overlay::TftWindowRect;
use image::RgbaImage;
use tft_core::{CalibrationStatus, CursorSlotContext, OccupiedSlot, RoundInfo};

mod types;

pub(crate) use types::{CaptureFn, FrameScan, ScanFlow, ScanInputs};

impl AppState {
    /// Capture the TFT client area and recognise it; `ScanFlow::Early` is the augment-modal fast path
    /// that already built a complete state.
    pub(crate) fn scan_window(
        &self,
        rect: TftWindowRect,
        ctx: &ScanInputs<'_>,
        scan: &mut FrameScan,
    ) -> ScanFlow {
        let capture_excluded = ctx.capture_excluded;
        let capture_ms = &mut scan.capture_ms;
        let cap_started = Instant::now();
        let frame_res = {
            let mut buf = self
                .capture_buffer
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            (ctx.capture)(&mut buf, rect, capture_excluded)
        };
        *capture_ms = cap_started.elapsed().as_millis() as u64;

        if let Ok(frame) = frame_res {
            return self.scan_frame(rect, &frame, ctx, scan);
        }
        ScanFlow::Continue
    }

    /// Recognise one captured frame of the window at `rect`: frame guard, calibration, OCR and board CV.
    /// Fills `scan`; returns `ScanFlow::Early` when the augment fast path already built a complete state.
    /// No runtime test on Linux (needs a captured window); covered by compile and text-equivalence checks only.
    fn scan_frame(
        &self,
        rect: TftWindowRect,
        frame: &RgbaImage,
        ctx: &ScanInputs<'_>,
        scan: &mut FrameScan,
    ) -> ScanFlow {
        let ScanInputs {
            now_ms,
            total_started,
            live_api_ms,
            cal,
            live_snap,
            session_snap,
            configured_riot_id,
            active_game_id,
            live_gold,
            live_level,
            live_hp,
            live_round,
            ..
        } = *ctx;
        let FrameScan {
            mut ocr_round,
            mut ocr_gold,
            mut ocr_level,
            mut ocr_xp,
            mut round_timer_secs,
            mut raw_stage_text,
            mut raw_gold_text,
            mut raw_level_text,
            mut raw_xp_text,
            mut raw_trait_text,
            mut raw_inspect_text,
            mut raw_unit_inspect_text,
            mut ocr_latency_ms,
            mut ocr_cache_hits,
            mut ocr_cache_misses,
            mut ocr_active,
            mut augments,
            mut shop_slots,
            mut cv_hexes,
            mut cv_bench,
            mut item_bench_slots,
            mut board_scan_status,
            mut board_owner,
            mut sidebar_players,
            mut cursor,
            mut scene,
            mut calibration_status,
            mut frame_usable,
            capture_ms,
            mut calibration_ms,
            mut cv_ms,
            mut ocr_ms,
        } = std::mem::take(scan);
        if !is_usable_game_frame(&frame, &self.tuning) {
            if !session_snap.last_shop.is_empty() {
                shop_slots = session_snap.last_shop.clone();
            }
            scene = session_snap.last_scene;
        } else {
            frame_usable = true;
            let cal_started = Instant::now();
            let layout = {
                let mut locked = self.locked_layout.lock().unwrap_or_else(|e| e.into_inner());
                self.calibrator.resolve_locked(
                    &mut locked,
                    Some(&frame),
                    (rect.width, rect.height),
                    cal,
                    false,
                )
            };
            calibration_ms = cal_started.elapsed().as_millis() as u64;

            if let Some(ref layout) = layout {
                calibration_status = Some(layout.status);
                *self
                    .last_resolved_layout
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(layout.clone());
                let raw_cursor = win_overlay::cursor_in_client(rect);
                cursor = resolve_cursor_slot_in_layout(raw_cursor, layout);

                if let Some(Ok(engine)) = self.ocr_engine.get() {
                    let forced = self.force_augment_scan.swap(false, Ordering::Relaxed);
                    let modal_cv = detect_augment_modal_cv_resolved(&frame, layout);
                    let had_augments = !session_snap.last_augments.is_empty();

                    // Fast real-time Augment path: when 3 augment cards appear, scan ONLY the
                    // 3 augment crops and short-circuit heavy board/shop OCR so HUD reacts fast.
                    if forced || modal_cv || had_augments {
                        let aug_started = Instant::now();
                        if let Ok(aug_res) = engine.scan_augments_fast_resolved(&frame, layout) {
                            ocr_ms = aug_started.elapsed().as_millis() as u64;
                            let catalog = self.catalog.read().unwrap_or_else(|e| e.into_inner());
                            let fast_augments =
                                build_augment_slots(&aug_res.augment_texts, &catalog);
                            if !fast_augments.is_empty() {
                                let fusion_started = Instant::now();
                                let live_connected = live_snap.is_some();
                                let mut player = PlayerIdentity::pinned_default();
                                let mut lobby_players = Vec::new();
                                if let Some(snap) = live_snap {
                                    player.source = PlayerIdentitySource::LiveClientApi;
                                    player.riot_id = snap.active_player_name.clone();
                                    lobby_players = snap.lobby_players.clone();
                                }
                                let self_id = if player.riot_id.is_empty() {
                                    configured_riot_id.as_str()
                                } else {
                                    player.riot_id.as_str()
                                };
                                let (resolved_hp, hp_source) =
                                    resolve_self_hp(live_hp, &lobby_players, &[], self_id);

                                let mut session =
                                    self.match_session.lock().unwrap_or_else(|e| e.into_inner());
                                if let Some((cx, cy)) = raw_cursor {
                                    let hovered_aug = layout
                                        .augment_slots
                                        .iter()
                                        .enumerate()
                                        .find(|(_, r)| {
                                            cx >= r.x
                                                && cx <= r.x + r.w
                                                && cy >= r.y
                                                && cy <= r.y + r.h + 0.12
                                        })
                                        .and_then(|(idx, _)| fast_augments.get(idx))
                                        .and_then(|a| a.matched_augment.clone());
                                    session.track_hovered_augment(hovered_aug);
                                }
                                let frame_id = session.next_frame();
                                let game_time = live_snap
                                    .as_ref()
                                    .map(|s| s.game_time_secs)
                                    .unwrap_or(session.last_game_time_secs);
                                let obs = session.fuse_observations(&ObservationInputs {
                                    now_ms,
                                    live_round,
                                    ocr_round: None,
                                    raw_stage_text: "",
                                    live_gold,
                                    ocr_gold: None,
                                    raw_gold_text: "",
                                    live_level,
                                    ocr_level: None,
                                    raw_level_text: "",
                                    ocr_xp: None,
                                    raw_xp_text: "",
                                    self_hp: resolved_hp,
                                    self_hp_source: hp_source,
                                });
                                let eff_round = obs.round.value.unwrap_or_default();
                                let eff_gold = obs.gold.value;
                                let eff_hp = obs.hp.value;
                                let eff_level = obs.level.value;
                                let kept_board = session.last_self_board.clone();
                                let kept_shop = session.last_shop.clone();
                                session.last_scene = SceneKind::AugmentSelect;
                                session.commit_frame(
                                    true,
                                    true,
                                    calibration_status,
                                    active_game_id,
                                    game_time,
                                    obs.clone(),
                                    None,
                                    kept_shop.clone(),
                                    fast_augments.clone(),
                                );
                                let fusion_ms = fusion_started.elapsed().as_millis() as u64;
                                return ScanFlow::Early(LiveGameState {
                                    source: DataSourceMode::Live,
                                    connected: true,
                                    live_api_connected: live_connected,
                                    ocr_active: true,
                                    window_attached: true,
                                    window_size: Some((rect.width, rect.height)),
                                    game_time_secs: game_time,
                                    round: eff_round,
                                    gold: eff_gold,
                                    hp: eff_hp,
                                    level: eff_level,
                                    xp_current: obs.xp.value.map(|(c, _)| c),
                                    xp_needed: obs.xp.value.map(|(_, n)| n),
                                    round_timer_secs: None,
                                    shop: kept_shop,
                                    augments: fast_augments,
                                    augment_history: session.augment_history.clone(),
                                    board: kept_board,
                                    ocr_latency_ms: aug_res.latency_ms,
                                    player,
                                    lobby_players,
                                    session_id: session.session_id,
                                    frame_id,
                                    observed_at_ms: now_ms,
                                    match_phase: session.phase,
                                    scene: SceneKind::AugmentSelect,
                                    observations: obs,
                                    performance: FramePerformance {
                                        live_api_ms,
                                        capture_ms,
                                        calibration_ms,
                                        cv_ms: 0,
                                        ocr_ms,
                                        fusion_ms,
                                        total_ms: total_started.elapsed().as_millis() as u64,
                                        cache_hits: aug_res.cache_hits,
                                        cache_misses: aug_res.cache_misses,
                                    },
                                });
                            }
                        } else if forced {
                            self.force_augment_scan.store(true, Ordering::Relaxed);
                        }
                    }

                    let cv_started = Instant::now();
                    let scan = scan_board_and_bench_detailed(&frame, layout);
                    item_bench_slots = scan_item_bench_slots_cv(&frame, layout);
                    cv_ms = cv_started.elapsed().as_millis() as u64;
                    cv_hexes = scan.hexes.clone();
                    cv_bench = scan.bench.clone();
                    board_scan_status = scan.scan_status;
                    board_owner = scan.owner;

                    let (cached_traits, cached_inspect) = self
                        .last_panel_texts
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    let has_cached_panels = !cached_traits.is_empty() || !cached_inspect.is_empty();
                    let ticks_since_full = self.ticks_since_full_scan.load(Ordering::Relaxed);
                    let probe_round = if live_round.is_some() {
                        live_round
                    } else if !matches!(
                        session_snap.last_scene,
                        SceneKind::Unknown | SceneKind::AugmentSelect
                    ) {
                        let probe_req = OcrScanRequest {
                            include_base: true,
                            include_gold: false,
                            include_level: false,
                            include_xp: false,
                            include_round_timer: false,
                            include_traits: false,
                            include_inspect: false,
                            include_shop: false,
                            include_unit_inspect: false,
                            include_augments: false,
                        };
                        engine
                            .scan_live_request_resolved(&frame, layout, false, probe_req)
                            .ok()
                            .and_then(|r| r.round)
                    } else {
                        None
                    };

                    let phase_decision = plan_live_ocr_phase(
                        session_snap.last_valid_round,
                        probe_round,
                        session_snap.last_scene,
                        live_gold.is_some(),
                        live_level.is_some(),
                        cursor.hovered_hex.is_some(),
                        cursor.hovered_bench.is_some(),
                        has_cached_panels,
                        ticks_since_full,
                        self.tuning.panel_refresh_ticks,
                    );
                    if phase_decision.full_phase_scan {
                        self.ticks_since_full_scan.store(0, Ordering::Relaxed);
                    } else {
                        self.ticks_since_full_scan.fetch_add(1, Ordering::Relaxed);
                    }

                    let ocr_started = Instant::now();
                    if let Ok(ocr_res) = engine.scan_live_request_resolved(
                        &frame,
                        layout,
                        forced,
                        phase_decision.req,
                    ) {
                        ocr_ms = ocr_started.elapsed().as_millis() as u64;
                        ocr_active = ocr_res.round.is_some()
                            || ocr_res.gold.is_some()
                            || ocr_res.level.is_some()
                            || !cv_hexes.is_empty()
                            || !item_bench_slots.is_empty()
                            || ocr_res.shop_texts.iter().any(|s| !s.trim().is_empty());
                        ocr_round = ocr_res.round;
                        ocr_gold = ocr_res.gold;
                        ocr_level = ocr_res.level;
                        ocr_xp = ocr_res.xp;
                        round_timer_secs = ocr_res.round_timer_secs;
                        raw_stage_text = ocr_res.stage_text;
                        raw_gold_text = ocr_res.gold_text;
                        raw_level_text = ocr_res.level_text;
                        raw_xp_text = ocr_res.xp_text;
                        if phase_decision.req.include_traits || phase_decision.req.include_inspect {
                            raw_trait_text = ocr_res.trait_text;
                            raw_inspect_text = ocr_res.inspect_text;
                            *self
                                .last_panel_texts
                                .lock()
                                .unwrap_or_else(|e| e.into_inner()) =
                                (raw_trait_text.clone(), raw_inspect_text.clone());
                        } else {
                            raw_trait_text = cached_traits;
                            raw_inspect_text = cached_inspect;
                        }
                        raw_unit_inspect_text = ocr_res.unit_inspect_text;
                        ocr_latency_ms = ocr_res.latency_ms;
                        ocr_cache_hits = ocr_res.cache_hits;
                        ocr_cache_misses = ocr_res.cache_misses;
                        let catalog = self.catalog.read().unwrap_or_else(|e| e.into_inner());
                        if phase_decision.req.include_shop {
                            shop_slots = build_shop_slots(&ocr_res.shop_texts, &catalog);
                        } else if !session_snap.last_shop.is_empty() {
                            shop_slots = session_snap.last_shop.clone();
                        }
                        augments = build_augment_slots(&ocr_res.augment_texts, &catalog);
                        sidebar_players = parse_lobby_sidebar_text(&raw_inspect_text, &catalog);
                        ocr_active = ocr_active
                            || !cv_bench.is_empty()
                            || !raw_trait_text.trim().is_empty()
                            || !raw_unit_inspect_text.trim().is_empty()
                            || !sidebar_players.is_empty();
                    } else {
                        ocr_ms = ocr_started.elapsed().as_millis() as u64;
                        if forced {
                            self.force_augment_scan.store(true, Ordering::Relaxed);
                        }
                    }

                    let has_shop = shop_slots.iter().any(|s| s.matched_champion.is_some());
                    scene = classify_scene(modal_cv, !augments.is_empty(), &scan, has_shop);
                } else {
                    let cv_started = Instant::now();
                    let scan = scan_board_and_bench_detailed(&frame, layout);
                    item_bench_slots = scan_item_bench_slots_cv(&frame, layout);
                    cv_ms = cv_started.elapsed().as_millis() as u64;
                    cv_hexes = scan.hexes.clone();
                    cv_bench = scan.bench.clone();
                    board_scan_status = scan.scan_status;
                    board_owner = scan.owner;
                    scene = classify_scene(false, false, &scan, false);
                }
            }
        }
        *scan = FrameScan {
            ocr_round,
            ocr_gold,
            ocr_level,
            ocr_xp,
            round_timer_secs,
            raw_stage_text,
            raw_gold_text,
            raw_level_text,
            raw_xp_text,
            raw_trait_text,
            raw_inspect_text,
            raw_unit_inspect_text,
            ocr_latency_ms,
            ocr_cache_hits,
            ocr_cache_misses,
            ocr_active,
            augments,
            shop_slots,
            cv_hexes,
            cv_bench,
            item_bench_slots,
            board_scan_status,
            board_owner,
            sidebar_players,
            cursor,
            scene,
            calibration_status,
            frame_usable,
            capture_ms,
            calibration_ms,
            cv_ms,
            ocr_ms,
        };
        ScanFlow::Continue
    }
}
