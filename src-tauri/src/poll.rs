use super::*;
use crate::workers::fresh_live_poll;

use crate::frame_scan::{CaptureFn, FrameScan, ScanFlow, ScanInputs};

impl AppState {
    pub(crate) fn poll_once_state(&self) -> LiveGameState {
        self.poll_with_capture(
            win_overlay::find_tft_client_rect(),
            &win_overlay::capture_client_rect_reused,
        )
    }

    /// One poll tick for the window at `win_rect`, grabbing its pixels through `capture` (a fixture in tests).
    pub(crate) fn poll_with_capture(
        &self,
        win_rect: Option<win_overlay::TftWindowRect>,
        capture: CaptureFn<'_>,
    ) -> LiveGameState {
        let total_started = Instant::now();
        let now_ms = now_epoch_ms();

        let live_started = Instant::now();
        let live_snap = match {
            let latest = self
                .latest_live_api
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            fresh_live_poll(
                &latest.1,
                latest.0.elapsed(),
                Duration::from_millis(self.tuning.live_api_max_age_ms),
            )
        } {
            LiveApiPoll::Snapshot(snapshot) => Some(snapshot),
            LiveApiPoll::OtherGame if !win_rect.is_some_and(|rect| rect.standalone) => {
                let mut session = self.match_session.lock().unwrap_or_else(|e| e.into_inner());
                let frame_id = session.next_frame();
                session.record_disconnect_tick();
                let mut out = LiveGameState::disconnected();
                out.session_id = session.session_id;
                out.frame_id = frame_id;
                out.observed_at_ms = now_ms;
                out.match_phase = session.phase;
                return out;
            }
            _ => None,
        };
        let live_api_ms = live_started.elapsed().as_millis() as u64;

        // Fresh GEP snapshot from the Overwolf bridge outranks live API + OCR for
        // shop/board/bench/augments/vitals/lobby until it goes stale (~5s).
        let gep = {
            let g = self.gep.lock().unwrap_or_else(|e| e.into_inner());
            (g.is_fresh(now_ms, tft_core::GEP_SNAPSHOT_MAX_AGE_MS) && g.match_state != Some(false))
                .then(|| g.clone())
        };

        let cal = &self.calibration;
        let session_snap = self
            .match_session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let active_game_id = self
            .riot_synced
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|s| s.identity.active_game_id);
        let configured_riot_id = self
            .riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .riot_id
            .clone();

        let mut scan = FrameScan::default();
        let capture_excluded = self.capture_excluded.load(Ordering::Relaxed);
        // GEP vitals win over the Riot live API when the bridge snapshot is fresh.
        let gep_me = gep.as_ref().map(|g| &g.me);
        let live_gold = gep_me
            .and_then(|m| m.gold)
            .or_else(|| live_snap.as_ref().and_then(|s| s.gold));
        let live_level = gep_me
            .and_then(|m| m.level)
            .or_else(|| live_snap.as_ref().and_then(|s| s.level));
        let live_hp = gep_me
            .and_then(|m| m.hp)
            .or_else(|| live_snap.as_ref().and_then(|s| s.hp));
        let live_round = live_snap
            .as_ref()
            .map(|s| s.estimated_round)
            .filter(|r| r.is_valid());

        if let Some(rect) = win_rect {
            let inputs = ScanInputs {
                now_ms,
                total_started,
                live_api_ms,
                cal,
                live_snap: &live_snap,
                session_snap: &session_snap,
                configured_riot_id: &configured_riot_id,
                active_game_id,
                capture_excluded,
                capture,
                live_gold,
                live_level,
                live_hp,
                live_round,
            };
            if let ScanFlow::Early(state) = self.scan_window(rect, &inputs, &mut scan) {
                return state;
            }
        }
        let FrameScan {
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
        } = scan;

        let fusion_started = Instant::now();
        let live_connected = live_snap.is_some();
        let connected = live_connected || ocr_active || gep.is_some();
        let game_time_secs = live_snap.as_ref().map(|s| s.game_time_secs).unwrap_or(0.0);

        let mut player = PlayerIdentity::pinned_default();
        let mut lobby_players = Vec::new();
        if let Some(snap) = live_snap {
            player.source = PlayerIdentitySource::LiveClientApi;
            player.riot_id = snap.active_player_name;
            lobby_players = snap.lobby_players;
        }
        let self_riot_id = if player.riot_id.is_empty() {
            configured_riot_id.as_str()
        } else {
            player.riot_id.as_str()
        };
        merge_ocr_sidebar_lobby(&mut lobby_players, &sidebar_players, self_riot_id);
        // GEP roster reports all 8 players with health+level — more reliable than OCR sidebar.
        if let Some(g) = &gep {
            let gep_lobby = g.lobby_players();
            if !gep_lobby.is_empty() {
                lobby_players = gep_lobby;
            }
        }

        let (self_hp, self_hp_source) =
            resolve_self_hp(live_hp, &lobby_players, &sidebar_players, self_riot_id);

        let mut session = self.match_session.lock().unwrap_or_else(|e| e.into_inner());
        let frame_id = session.next_frame();
        let effective_round = ocr_round.or(live_round);
        let is_new_match =
            session.detect_new_match(connected, active_game_id, game_time_secs, effective_round);
        if is_new_match {
            session.reset_for_new_match(active_game_id);
            *self.locked_layout.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self
                .last_panel_texts
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = (String::new(), String::new());
            self.ticks_since_full_scan.store(0, Ordering::Relaxed);
            if let Some(Ok(engine)) = self.ocr_engine.get() {
                engine.clear_session_cache();
            }
        }

        let round_timer_secs = session.round_timer_secs(round_timer_secs, effective_round, now_ms);
        let mut observations = session.fuse_observations(&ObservationInputs {
            now_ms,
            live_round,
            ocr_round,
            raw_stage_text: &raw_stage_text,
            live_gold,
            ocr_gold,
            raw_gold_text: &raw_gold_text,
            live_level,
            ocr_level,
            raw_level_text: &raw_level_text,
            ocr_xp,
            raw_xp_text: &raw_xp_text,
            self_hp,
            self_hp_source,
        });
        // GEP `me.xp` is the only channel reporting XP progress; OCR cannot read it.
        if let Some(g) = &gep {
            if let (Some(cur), Some(max)) = (g.me.xp_current, g.me.xp_needed) {
                observations.xp = tft_core::Observation::observed(
                    (cur, max),
                    tft_core::ObservationSource::LiveClientApi,
                    Some(1.0),
                    now_ms,
                    frame_id,
                );
            }
        }
        let round = observations.round.value.unwrap_or_default();
        let gold = observations.gold.value;
        let level = observations.level.value;
        let hp = observations.hp.value;
        let xp_current = observations.xp.value.map(|(c, _)| c);
        let xp_needed = observations.xp.value.map(|(_, n)| n);

        let same_round =
            !is_new_match && round.is_valid() && session.last_valid_round == Some(round);
        let catalog = self.catalog.read().unwrap_or_else(|e| e.into_inner());
        // GEP slots carry exact DA_* identities resolved via the catalog — prefer
        // them over OCR text matching and CV-only occupancy when the feed is fresh.
        let (cv_hexes, cv_bench) = match &gep {
            Some(g) => (
                if g.seen_keys.contains("board.board_pieces") {
                    g.board_hexes(&catalog)
                } else {
                    cv_hexes
                },
                if g.seen_keys.contains("bench.bench_pieces") {
                    g.bench_slots(&catalog)
                } else {
                    cv_bench
                },
            ),
            None => (cv_hexes, cv_bench),
        };
        let shop_slots = gep
            .as_ref()
            .and_then(|g| g.shop_slots(&catalog))
            .unwrap_or(shop_slots);
        let augments = gep
            .as_ref()
            .and_then(|g| g.augment_slots(&catalog))
            .unwrap_or(augments);
        // GEP board data is independent of frame capture — build from it even on
        // unusable/loading frames instead of carrying the previous board over.
        let gep_board = gep.as_ref().is_some_and(|g| {
            g.seen_keys.contains("board.board_pieces")
                || g.seen_keys.contains("bench.bench_pieces")
        });
        let mut board = if frame_usable || gep_board {
            let prev_board_opt = if is_new_match {
                None
            } else {
                Some(&session.last_self_board)
            };
            let prev_gold = if is_new_match {
                None
            } else {
                session.last_observations.gold.value
            };
            let prev_shop = if is_new_match {
                &[][..]
            } else {
                &session.last_shop[..]
            };
            let identity_ctx = BoardIdentityContext {
                prev_board: prev_board_opt,
                prev_shop,
                curr_shop: &shop_slots,
                prev_gold,
                curr_gold: gold,
                cursor,
                same_round,
                preserve_board_on_transition: connected && !is_new_match,
                board_scan_status,
                board_owner,
                unit_inspect_text: Some(&raw_unit_inspect_text),
            };
            let mut b = build_board_state_with_identity(
                cv_hexes,
                cv_bench,
                &raw_trait_text,
                &raw_inspect_text,
                &identity_ctx,
                &catalog,
            );
            b.item_bench_count = item_bench_slots.len();
            b.item_bench_occupied_slots = item_bench_slots;
            b
        } else if is_new_match {
            BoardState::default()
        } else {
            session.last_self_board.clone()
        };

        if let Some(g) = &gep {
            if g.self_item_owner().is_some() {
                board.item_bench_count = g.self_item_bench_count();
            }
            g.merge_observed_items(&catalog, &mut board.observed_items);
        }

        if !connected && board.owner == BoardOwner::Unknown {
            board.scan_status = BoardScanStatus::Unknown;
        }
        let next_self_board = if board.owner != BoardOwner::OpponentBoard {
            Some(board.clone())
        } else {
            None
        };
        session.last_scene = scene;
        session.commit_frame(
            connected,
            win_rect.is_some(),
            calibration_status,
            active_game_id,
            game_time_secs,
            observations.clone(),
            next_self_board,
            shop_slots.clone(),
            augments.clone(),
        );
        let fusion_ms = fusion_started.elapsed().as_millis() as u64;

        LiveGameState {
            source: DataSourceMode::Live,
            connected,
            live_api_connected: live_connected,
            ocr_active,
            window_attached: win_rect.is_some(),
            window_size: win_rect.map(|r| (r.width, r.height)),
            game_time_secs,
            round,
            gold,
            hp,
            level,
            xp_current,
            xp_needed,
            round_timer_secs,
            shop: shop_slots,
            augments,
            augment_history: session.augment_history.clone(),
            board,
            ocr_latency_ms,
            player,
            lobby_players,
            session_id: session.session_id,
            frame_id,
            observed_at_ms: now_ms,
            match_phase: session.phase,
            scene,
            observations,
            performance: FramePerformance {
                live_api_ms,
                capture_ms,
                calibration_ms,
                cv_ms,
                ocr_ms,
                fusion_ms,
                total_ms: total_started.elapsed().as_millis() as u64,
                cache_hits: ocr_cache_hits,
                cache_misses: ocr_cache_misses,
            },
        }
    }
}

// `TftWindowRect` carries an `hwnd` on Windows, so a fixture rect can only be built off-Windows.
#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use super::*;
    use crate::win_overlay::TftWindowRect;
    use image::RgbaImage;
    use tft_core::ObservationStatus;

    fn fixture() -> RgbaImage {
        image::load_from_memory(include_bytes!(
            "../../crates/tft-core/tests/fixtures/hud_mock_1080p.png"
        ))
        .expect("fixture decodes")
        .to_rgba8()
    }

    /// The mock HUD also shows the augment modal, which sends the poll down its augment fast path. Flatten the
    /// three augment cards so the frame reads as an ordinary planning HUD.
    fn fixture_without_augment_modal() -> RgbaImage {
        let mut frame = fixture();
        let (w, h) = (frame.width() as f32, frame.height() as f32);
        for r in tft_core::default_augment_slots() {
            let (x0, y0) = ((r.x * w) as u32, (r.y * h) as u32);
            let (x1, y1) = (((r.x + r.w) * w) as u32 + 8, ((r.y + r.h) * h) as u32 + 8);
            for y in y0.saturating_sub(8)..y1.min(frame.height()) {
                for x in x0.saturating_sub(8)..x1.min(frame.width()) {
                    frame.put_pixel(x, y, image::Rgba([40, 40, 44, 255]));
                }
            }
        }
        frame
    }

    fn rect() -> TftWindowRect {
        TftWindowRect {
            standalone: false,
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
        }
    }

    /// The OCR engine loads on a background thread; ticks before it is ready run without OCR by design.
    fn ready_state() -> AppState {
        let state = AppState::new();
        let deadline = Instant::now() + Duration::from_secs(60);
        while state.ocr_engine.get().is_none() {
            assert!(Instant::now() < deadline, "OCR engine did not load in 60s");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            matches!(state.ocr_engine.get(), Some(Ok(_))),
            "OCR engine failed to load"
        );
        state
    }

    fn tick(state: &AppState, frame: Option<&RgbaImage>) -> LiveGameState {
        let capture = |_: &mut win_overlay::CaptureBuffer, _: TftWindowRect, _: bool| {
            frame
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("capture failed"))
        };
        state.poll_with_capture(Some(rect()), &capture)
    }

    #[test]
    fn poll_tick_on_fixture_reads_hud_fuses_and_advances_frames() {
        let state = ready_state();
        let frame = fixture_without_augment_modal();
        let first = tick(&state, Some(&frame));
        let second = tick(&state, Some(&frame));

        assert!(second.window_attached && second.ocr_active);
        assert_eq!((second.round.stage, second.round.round), (3, 2));
        assert_eq!((second.gold, second.level), (Some(46), Some(6)));
        assert_eq!(
            second
                .shop
                .iter()
                .filter(|s| s.matched_champion.is_some())
                .count(),
            5
        );
        assert_eq!(second.observations.gold.status, ObservationStatus::Observed);
        assert_eq!(second.session_id, first.session_id);
        assert!(second.frame_id > first.frame_id);
    }

    #[test]
    fn augment_modal_takes_the_fast_path_and_reads_all_three_cards() {
        let state = ready_state();
        let frame = fixture();
        let out = tick(&state, Some(&frame));
        assert_eq!(out.scene, tft_core::SceneKind::AugmentSelect);
        assert_eq!(
            out.augments
                .iter()
                .filter(|a| a.matched_augment.is_some())
                .count(),
            3
        );
    }

    #[test]
    fn unusable_or_failed_capture_keeps_last_values_without_marking_them_observed() {
        let state = ready_state();
        let frame = fixture_without_augment_modal();
        tick(&state, Some(&frame));
        tick(&state, Some(&frame));

        let black = RgbaImage::new(1920, 1080);
        let after_black = tick(&state, Some(&black));
        assert_eq!(
            after_black.gold,
            Some(46),
            "a loading frame must not erase gold"
        );
        assert_ne!(
            after_black.observations.gold.status,
            ObservationStatus::Observed
        );
        assert_eq!(
            after_black
                .shop
                .iter()
                .filter(|s| s.matched_champion.is_some())
                .count(),
            5,
            "shop is carried over a black frame"
        );

        let after_error = tick(&state, None);
        assert!(after_error.window_attached);
        assert_ne!(
            after_error.observations.gold.status,
            ObservationStatus::Observed
        );
    }

    fn push_gep_snapshot(state: &AppState) {
        state
            .gep
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .apply_post_body(&serde_json::json!({
                "snapshot": {
                    "store": {"shop_pieces": "{\"slot_1\":{\"name\":\"DA_Ekko19\"},\"slot_2\":{\"name\":\"DA_Gnar19\"}}"},
                    "board": {"board_pieces": "{\"cell_1\":{\"name\":\"DA_Annie19\",\"level\":\"2\"}}"},
                    "bench": {"bench_pieces": "{\"cell_1\":{\"name\":\"DA_Bard19\",\"level\":\"1\"}}"},
                    "me": {
                        "summoner_name": "GepTestDummy",
                        "gold": "77",
                        "health": "55",
                        "xp": "{\"level\":8,\"current_xp\":10,\"xp_max\":68}"
                    },
                    "match_info": {"match_state": "true"},
                    "roster": {"player_status": "{\"GepTestDummy\":{\"index\":0,\"health\":55,\"xp\":8,\"localplayer\":true,\"tag_line\":\"T1\"}}"}
                }
            }));
    }

    #[test]
    fn fresh_gep_snapshot_overrides_shop_board_vitals_and_lobby() {
        let state = AppState::new();
        push_gep_snapshot(&state);
        let frame = fixture_without_augment_modal();
        let out = tick(&state, Some(&frame));

        assert!(out.connected);
        assert_eq!(
            out.shop[0].matched_api_name.as_deref(),
            Some("DA_Ekko19")
        );
        assert_eq!(
            out.shop[1].matched_api_name.as_deref(),
            Some("DA_Gnar19")
        );
        assert!(out.shop[2].matched_champion.is_none());
        assert_eq!(out.gold, Some(77));
        assert_eq!(out.hp, Some(55));
        assert_eq!(out.level, Some(8));
        assert_eq!((out.xp_current, out.xp_needed), (Some(10), Some(68)));
        assert!(
            out.board
                .occupied_hexes
                .iter()
                .any(|s| s.index == 0 && s.stars == 2)
        );
        assert!(out.board.bench_slots.iter().any(|s| s.index == 0));
        assert!(
            out.lobby_players
                .iter()
                .any(|p| p.is_self && p.riot_id.contains("GepTestDummy") && p.hp == Some(55))
        );
    }

    #[test]
    fn stale_gep_snapshot_is_ignored() {
        let state = AppState::new();
        push_gep_snapshot(&state);
        state
            .gep
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .received_at_ms = 0;
        let frame = fixture_without_augment_modal();
        let out = tick(&state, Some(&frame));

        assert_ne!(out.gold, Some(77));
        assert!(
            out.lobby_players
                .iter()
                .all(|p| !p.riot_id.contains("GepTestDummy"))
        );
        assert!(
            out.board
                .occupied_hexes
                .iter()
                .all(|s| s
                    .unit
                    .as_ref()
                    .map(|u| u.source)
                    != Some(tft_core::HexIdentitySource::GameEvents))
        );
    }

    #[test]
    fn no_window_means_detached_state_and_no_recognised_values() {
        let state = AppState::new();
        let capture = |_: &mut win_overlay::CaptureBuffer, _: TftWindowRect, _: bool| {
            Err(anyhow::anyhow!("unreachable without a window"))
        };
        let out = state.poll_with_capture(None, &capture);
        assert!(!out.window_attached && !out.ocr_active);
        assert_eq!(out.gold, None);
    }
}
