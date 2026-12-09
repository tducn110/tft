mod riot_state;
#[allow(dead_code)]
mod state_cache;
mod win_overlay;
mod window_manager;

use riot_state::{
    RiotPlayerConfig, data_dir, load_match_history_cache, load_riot_player_config,
    match_history_cache_path, merge_ocr_sidebar_lobby, merge_player_identity,
    riot_player_config_path,
};
use serde::Serialize;
use state_cache::StateCache;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State};
use tft_core::{
    AugmentChoiceState, AugmentInfo, BoardIdentityContext, BoardState, ChampionInfo,
    DEFAULT_RIOT_ID, DataSourceMode, HudCalibration, ItemInfo, LcuDetectedPlayer, LiveApiPoll,
    LiveGameState, MatchHistoryPayload, MetaComp, OverlaySnapshot, PlayerIdentity,
    PlayerIdentitySource, RiotApiClient, RiotApiSyncResult, RiotLiveApiClient, ShopSlotState,
    TftCatalog, TftOcrEngine, TraitInfo, advise_economy, annotate_augments, annotate_shop,
    build_augment_slots, build_board_state_with_identity, build_shop_slots,
    detect_augment_modal_cv, detect_lcu_player, evaluate_board_positioning, normalize_platform,
    parse_lobby_sidebar_text, parse_riot_id, resolve_cursor_slot, roll_odds_for_level,
    save_json_atomic, scan_board_and_bench_cv, scan_item_bench_cv, suggest_comps,
    sync_latest_dataset,
};
use window_manager::{
    apply_click_through, configure_spatial_hud, hide_overlay_windows, log_window_error,
    setup_tray_and_shortcuts, sync_spatial_hud,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSummary {
    pub patch: String,
    pub set_number: u8,
    pub total_champions: usize,
    pub total_comps: usize,
    pub champions: Vec<ChampionInfo>,
    pub traits: Vec<TraitInfo>,
    pub augments: Vec<AugmentInfo>,
    pub comps: Vec<MetaComp>,
    pub items: Vec<ItemInfo>,
    pub component_items: Vec<ItemInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrDiagnostic {
    pub window_found: bool,
    pub window_size: Option<(u32, u32)>,
    pub engine_ready: bool,
    pub latency_ms: u64,
    pub stage_text: String,
    pub gold_text: String,
    pub level_text: String,
    pub trait_text: String,
    pub inspect_text: String,
    pub board_hex_count: usize,
    pub bench_count: usize,
    pub shop_texts: Vec<String>,
    pub augment_texts: Vec<String>,
    pub message: String,
}

pub struct AppState {
    catalog: Arc<RwLock<TftCatalog>>,
    live_api: Option<RiotLiveApiClient>,
    riot_api: Option<RiotApiClient>,
    riot_config: Mutex<RiotPlayerConfig>,
    riot_synced: Mutex<Option<RiotApiSyncResult>>,
    riot_status_message: Mutex<Option<String>>,
    match_history: Mutex<Option<MatchHistoryPayload>>,
    lcu_player: Mutex<Option<LcuDetectedPlayer>>,
    ocr_engine: Arc<OnceLock<Result<TftOcrEngine, String>>>,
    state_cache: StateCache,
    sync_lock: Arc<tokio::sync::Mutex<()>>,
    riot_sync_lock: Arc<tokio::sync::Mutex<()>>,
    match_sync_lock: Arc<tokio::sync::Mutex<()>>,
    pinned_slug: Mutex<Option<String>>,
    calibration: HudCalibration,
    pub(crate) click_through: AtomicBool,
    pub(crate) debug_boxes: AtomicBool,
    pub(crate) board_guide: AtomicBool,
    pub(crate) overlays_hidden: AtomicBool,
    pub(crate) capture_excluded: AtomicBool,
    pub(crate) force_augment_scan: AtomicBool,
    pub(crate) poll_wake: Arc<tokio::sync::Notify>,
}

impl AppState {
    fn new() -> Self {
        let dataset_path = data_dir().join("dataset_vi.json");
        let catalog = TftCatalog::load_with_override(Some(&dataset_path))
            .expect("bundled TFT Set 19 dataset must load");
        let calibration = HudCalibration::default();
        let riot_config = load_riot_player_config(&riot_player_config_path());
        let match_history = load_match_history_cache(&match_history_cache_path());

        let ocr_engine = Arc::new(OnceLock::new());
        let ocr_clone = Arc::clone(&ocr_engine);
        std::thread::spawn(move || {
            let res = TftOcrEngine::new().map_err(|e| e.to_string());
            match &res {
                Ok(engine) => window_manager::log_window_error("ocr_init", engine.backend_label()),
                Err(err) => window_manager::log_window_error("ocr_init_err", err),
            }
            let _ = ocr_clone.set(res);
        });

        Self {
            catalog: Arc::new(RwLock::new(catalog)),
            live_api: RiotLiveApiClient::new().ok(),
            riot_api: RiotApiClient::new().ok(),
            riot_config: Mutex::new(riot_config),
            riot_synced: Mutex::new(None),
            riot_status_message: Mutex::new(None),
            match_history: Mutex::new(match_history),
            lcu_player: Mutex::new(None),
            ocr_engine,
            state_cache: StateCache::new(LiveGameState::disconnected()),
            sync_lock: Arc::new(tokio::sync::Mutex::new(())),
            riot_sync_lock: Arc::new(tokio::sync::Mutex::new(())),
            match_sync_lock: Arc::new(tokio::sync::Mutex::new(())),
            pinned_slug: Mutex::new(None),
            calibration,
            click_through: AtomicBool::new(false),
            debug_boxes: AtomicBool::new(false),
            board_guide: AtomicBool::new(true),
            overlays_hidden: AtomicBool::new(false),
            capture_excluded: AtomicBool::new(false),
            force_augment_scan: AtomicBool::new(false),
            poll_wake: Arc::new(tokio::sync::Notify::new()),
        }
    }

    fn has_riot_api_access(&self) -> bool {
        self.riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .has_riot_api_access()
    }

    fn catalog_summary(&self) -> CatalogSummary {
        let cat = self.catalog.read().unwrap_or_else(|e| e.into_inner());
        CatalogSummary {
            patch: cat.dataset.patch.clone(),
            set_number: cat.dataset.set_number,
            total_champions: cat.dataset.champions.len(),
            total_comps: cat.dataset.comps.len(),
            champions: cat.dataset.champions.clone(),
            traits: cat.dataset.traits.clone(),
            augments: cat.dataset.augments.clone(),
            comps: cat.dataset.comps.clone(),
            items: cat
                .dataset
                .items
                .iter()
                .filter(|i| !i.is_component)
                .cloned()
                .collect(),
            component_items: cat
                .dataset
                .items
                .iter()
                .filter(|i| i.is_component)
                .cloned()
                .collect(),
        }
    }

    pub(crate) fn build_snapshot(&self) -> OverlaySnapshot {
        let mut game_state = self.state_cache.snapshot();
        {
            let config = self.riot_config.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let lcu = self.lcu_player.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let synced = self.riot_synced.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let status_msg = self
                .riot_status_message
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let api_access_mode = config.api_access_mode();
            let api_key_configured = api_access_mode != "none";
            merge_player_identity(
                &mut game_state,
                &config,
                lcu.as_ref(),
                synced.as_ref(),
                status_msg.as_deref(),
                api_key_configured,
                api_access_mode,
            );
        }

        let catalog = self.catalog.read().unwrap_or_else(|e| e.into_inner());
        let pinned_slug = self
            .pinned_slug
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let pinned_comp = pinned_slug
            .as_deref()
            .and_then(|slug| catalog.find_comp(slug))
            .cloned();

        let actionable = game_state.connected && game_state.hp != Some(0);
        annotate_shop(
            &mut game_state.shop,
            &catalog,
            if actionable { pinned_comp.as_ref() } else { None },
        );
        let stage_label = game_state.round.label();
        if actionable {
            annotate_augments(
                &mut game_state.augments,
                &catalog,
                &stage_label,
                pinned_comp.as_ref(),
            );
        }
        if game_state.hp != Some(0) {
            if let Some(ref comp) = pinned_comp {
                game_state.board.positioning =
                    Some(evaluate_board_positioning(&game_state.board, comp, &catalog));
            } else {
                game_state.board.positioning = None;
            }
        } else {
            game_state.board.positioning = None;
        }
        let suggested_comps = suggest_comps(&game_state, &catalog, 3);
        let economy = advise_economy(&game_state, pinned_comp.as_ref());
        let roll_odds = game_state.level.map(roll_odds_for_level);

        OverlaySnapshot {
            state: game_state,
            economy,
            roll_odds,
            pinned_comp,
            suggested_comps,
            calibration: self.calibration.clone(),
            click_through: self.click_through.load(Ordering::Relaxed),
            debug_boxes: self.debug_boxes.load(Ordering::Relaxed),
            board_guide: self.board_guide.load(Ordering::Relaxed),
        }
    }

    fn poll_once_state(&self) -> LiveGameState {
        let win_rect = win_overlay::find_tft_client_rect();
        let live_snap = match self.live_api.as_ref().map(RiotLiveApiClient::poll) {
            Some(LiveApiPoll::Snapshot(snapshot)) => Some(snapshot),
            Some(LiveApiPoll::OtherGame) if !win_rect.is_some_and(|rect| rect.standalone) => {
                return LiveGameState::disconnected();
            }
            _ => None,
        };
        let cal = &self.calibration;

        let mut ocr_round = None;
        let mut ocr_gold = None;
        let mut ocr_level = None;
        let mut ocr_latency_ms = 0u64;
        let mut ocr_active = false;
        let mut augments: Vec<AugmentChoiceState> = Vec::new();
        let mut shop_slots: Vec<ShopSlotState> = (0..5)
            .map(|slot| ShopSlotState {
                slot,
                raw_text: String::new(),
                matched_champion: None,
                matched_api_name: None,
                icon_url: String::new(),
                cost: None,
                should_buy: false,
                highlight_reason: None,
            })
            .collect();

        let prev_state = self.state_cache.snapshot();
        let mut board = BoardState::default();
        let mut sidebar_players: Vec<(String, Option<u8>)> = Vec::new();
        let capture_excluded = self.capture_excluded.load(Ordering::Relaxed);
        let live_gold = live_snap.as_ref().and_then(|s| s.gold);
        let live_level = live_snap.as_ref().and_then(|s| s.level);
        let live_round = live_snap
            .as_ref()
            .map(|s| s.estimated_round)
            .filter(|r| r.is_valid());
        if let Some(rect) = win_rect {
            let cursor = resolve_cursor_slot(win_overlay::cursor_in_client(rect), cal);
            if let Ok(frame) = win_overlay::capture_client_rect(rect, capture_excluded) {
                if let Some(Ok(engine)) = self.ocr_engine.get() {
                    let forced = self.force_augment_scan.swap(false, Ordering::Relaxed);
                    let modal_cv = detect_augment_modal_cv(&frame, cal);
                    let had_augments = !prev_state.augments.is_empty();

                    // Fast real-time Augment path: when 3 augment cards appear (via CV banner check,
                    // user F8/button trigger, or active modal reroll), scan ONLY the 3 augment crops
                    // and short-circuit heavy board/shop OCR so the HUD reacts in <100ms.
                    if forced || modal_cv || had_augments {
                        if let Ok(aug_res) = engine.scan_augments_fast(&frame, cal) {
                            let catalog = self.catalog.read().unwrap_or_else(|e| e.into_inner());
                            let fast_augments = build_augment_slots(&aug_res.augment_texts, &catalog);
                            if !fast_augments.is_empty() {
                                let live_connected = live_snap.is_some();
                                let mut player = PlayerIdentity::pinned_default();
                                let mut lobby_players = prev_state.lobby_players.clone();
                                if let Some(ref snap) = live_snap {
                                    player.source = PlayerIdentitySource::LiveClientApi;
                                    player.riot_id = snap.active_player_name.clone();
                                    lobby_players = snap.lobby_players.clone();
                                }
                                return LiveGameState {
                                    source: DataSourceMode::Live,
                                    connected: true,
                                    live_api_connected: live_connected,
                                    ocr_active: true,
                                    window_attached: true,
                                    window_size: Some((rect.width, rect.height)),
                                    game_time_secs: live_snap
                                        .as_ref()
                                        .map(|s| s.game_time_secs)
                                        .unwrap_or(prev_state.game_time_secs),
                                    round: if prev_state.round.is_valid() {
                                        prev_state.round
                                    } else {
                                        live_round.unwrap_or_default()
                                    },
                                    gold: live_gold.or(prev_state.gold),
                                    hp: live_snap.as_ref().and_then(|s| s.hp).or(prev_state.hp),
                                    level: live_level.or(prev_state.level),
                                    shop: prev_state.shop,
                                    augments: fast_augments,
                                    board: prev_state.board,
                                    ocr_latency_ms: aug_res.latency_ms,
                                    player,
                                    lobby_players,
                                };
                            }
                        } else if forced {
                            self.force_augment_scan.store(true, Ordering::Relaxed);
                        }
                    }

                    let (cv_hexes, cv_bench) = scan_board_and_bench_cv(&frame, cal);
                    let item_bench_count = scan_item_bench_cv(&frame, cal);
                    if let Ok(ocr_res) = engine.scan_live_frame_with_opts(
                        &frame,
                        cal,
                        forced,
                        live_gold.is_none(),
                        live_level.is_none(),
                    ) {
                        ocr_active = ocr_res.round.is_some()
                            || ocr_res.gold.is_some()
                            || ocr_res.level.is_some()
                            || !cv_hexes.is_empty()
                            || item_bench_count > 0
                            || ocr_res.shop_texts.iter().any(|s| !s.trim().is_empty());
                        ocr_round = ocr_res.round;
                        ocr_gold = ocr_res.gold;
                        ocr_level = ocr_res.level;
                        ocr_latency_ms = ocr_res.latency_ms;
                        let catalog = self.catalog.read().unwrap_or_else(|e| e.into_inner());
                        shop_slots = build_shop_slots(&ocr_res.shop_texts, &catalog);
                        augments = build_augment_slots(&ocr_res.augment_texts, &catalog);
                        let effective_round = ocr_round.or(live_round);
                        let same_round = effective_round.is_some()
                            && effective_round == Some(prev_state.round);
                        let is_new_match = effective_round
                            .is_some_and(|r| r.stage == 1 && prev_state.round.stage >= 2);
                        let identity_ctx = BoardIdentityContext {
                            prev_board: Some(&prev_state.board),
                            prev_shop: &prev_state.shop,
                            curr_shop: &shop_slots,
                            prev_gold: prev_state.gold,
                            curr_gold: ocr_gold.or(live_gold),
                            cursor,
                            same_round,
                            preserve_board_on_transition: prev_state.connected && !is_new_match,
                        };
                        board = build_board_state_with_identity(
                            cv_hexes,
                            cv_bench,
                            &ocr_res.trait_text,
                            &ocr_res.inspect_text,
                            &identity_ctx,
                            &catalog,
                        );
                        board.item_bench_count = item_bench_count;
                        sidebar_players = parse_lobby_sidebar_text(&ocr_res.inspect_text, &catalog);
                        ocr_active = ocr_active
                            || !board.bench_slots.is_empty()
                            || !board.observed_traits.is_empty()
                            || !board.observed_items.is_empty()
                            || board.inspected_unit.is_some()
                            || !sidebar_players.is_empty();
                    } else if forced {
                        self.force_augment_scan.store(true, Ordering::Relaxed);
                    }
                } else {
                    let (cv_hexes, cv_bench) = scan_board_and_bench_cv(&frame, cal);
                    board.occupied_hexes = cv_hexes;
                    board.bench_slots = cv_bench;
                    board.item_bench_count = scan_item_bench_cv(&frame, cal);
                }
            }
        }

        let live_connected = live_snap.is_some();
        let game_time_secs = live_snap.as_ref().map(|s| s.game_time_secs).unwrap_or(0.0);
        let round = ocr_round.or(live_round).unwrap_or_default();
        let gold = ocr_gold.or(live_gold);
        let level = ocr_level.or(live_level);
        let hp = live_snap.as_ref().and_then(|s| s.hp);

        let mut player = PlayerIdentity::pinned_default();
        let mut lobby_players = Vec::new();
        if let Some(snap) = live_snap {
            player.source = PlayerIdentitySource::LiveClientApi;
            player.riot_id = snap.active_player_name;
            lobby_players = snap.lobby_players;
        }
        merge_ocr_sidebar_lobby(&mut lobby_players, &sidebar_players, &player.riot_id);

        LiveGameState {
            source: DataSourceMode::Live,
            connected: live_connected || ocr_active,
            live_api_connected: live_connected,
            ocr_active,
            window_attached: win_rect.is_some(),
            window_size: win_rect.map(|r| (r.width, r.height)),
            game_time_secs,
            round,
            gold,
            hp,
            level,
            shop: shop_slots,
            augments,
            board,
            ocr_latency_ms,
            player,
            lobby_players,
        }
    }

    fn refresh_lcu_player(&self) {
        let detected = detect_lcu_player();
        *self.lcu_player.lock().unwrap_or_else(|e| e.into_inner()) = detected;
    }

    fn sync_riot_player_blocking(&self) -> Result<(), String> {
        self.refresh_lcu_player();
        let cfg = self
            .riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if !cfg.has_riot_api_access() {
            let msg = "Chưa cấu hình Riot API Key hoặc Riot Proxy. Hãy nhập key hoặc đặt TFT_RIOT_PROXY_URL để đồng bộ hạng & trạng thái trận."
                .to_string();
            *self
                .riot_status_message
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
            return Err(msg);
        }
        let api_key = cfg.effective_api_key();
        let Some(client) = self.riot_api.as_ref() else {
            let msg = "Không thể khởi tạo Riot API HTTP client".to_string();
            *self
                .riot_status_message
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
            return Err(msg);
        };
        match client.sync_player(&cfg.riot_id, &cfg.region, api_key.as_deref()) {
            Ok(result) => {
                let note = result.identity.status_message.clone();
                *self.riot_synced.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
                *self
                    .riot_status_message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = note;
                Ok(())
            }
            Err(err) => {
                let msg = err.to_string();
                *self
                    .riot_status_message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
                Err(msg)
            }
        }
    }

    fn current_match_history(&self) -> MatchHistoryPayload {
        let cfg = self
            .riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(cached) = self
            .match_history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            if cached.riot_id.eq_ignore_ascii_case(&cfg.riot_id)
                && cached.region.eq_ignore_ascii_case(&cfg.region)
            {
                return cached.clone();
            }
        }
        MatchHistoryPayload::empty(cfg.riot_id, cfg.region)
    }

    fn refresh_match_history_blocking(&self, count: u8) -> Result<MatchHistoryPayload, String> {
        let cfg = self
            .riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if !cfg.has_riot_api_access() {
            return Err(
                "Chưa cấu hình Riot API Key hoặc Riot Proxy. Hãy nhập key hoặc đặt TFT_RIOT_PROXY_URL để tải lịch sử trận TFT."
                    .to_string(),
            );
        }
        let api_key = cfg.effective_api_key();
        let Some(client) = self.riot_api.as_ref() else {
            return Err("Không thể khởi tạo Riot API HTTP client".to_string());
        };
        let cached_matches = self
            .match_history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .filter(|c| {
                c.riot_id.eq_ignore_ascii_case(&cfg.riot_id)
                    && c.region.eq_ignore_ascii_case(&cfg.region)
            })
            .map(|c| c.matches.clone())
            .unwrap_or_default();

        let payload = client
            .fetch_match_history(&cfg.riot_id, &cfg.region, api_key.as_deref(), &cached_matches, count)
            .map_err(|e| e.to_string())?;
        save_json_atomic(&match_history_cache_path(), &payload).map_err(|e| e.to_string())?;
        *self.match_history.lock().unwrap_or_else(|e| e.into_inner()) = Some(payload.clone());
        Ok(payload)
    }
}

pub(crate) fn publish_snapshot(app: &AppHandle, state: &AppState) -> OverlaySnapshot {
    let snap = state.build_snapshot();
    sync_spatial_hud(app, &snap, win_overlay::find_tft_client_rect());
    let _ = app.emit("overlay:snapshot", &snap);
    snap
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> OverlaySnapshot {
    state.build_snapshot()
}

#[tauri::command]
fn get_catalog_summary(state: State<'_, AppState>) -> CatalogSummary {
    state.catalog_summary()
}

#[tauri::command]
fn custom_team_code(
    state: State<'_, AppState>,
    set_number: u8,
    units: Vec<String>,
) -> Result<String, String> {
    state
        .catalog
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .custom_team_code(set_number, &units)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn pin_comp(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: Option<String>,
) -> Result<OverlaySnapshot, String> {
    if let Some(ref slug) = slug {
        if state
            .catalog
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .find_comp(slug)
            .is_none()
        {
            return Err("Đội hình không còn tồn tại trong dữ liệu hiện tại".into());
        }
    }
    *state.pinned_slug.lock().unwrap_or_else(|e| e.into_inner()) = slug;
    Ok(publish_snapshot(&app, &state))
}

#[tauri::command]
fn set_riot_player(
    app: AppHandle,
    state: State<'_, AppState>,
    riot_id: String,
    region: Option<String>,
    api_key: Option<String>,
    clear_api_key: Option<bool>,
) -> Result<OverlaySnapshot, String> {
    let trimmed_id = riot_id.trim();
    let canonical_id = if trimmed_id.is_empty() {
        DEFAULT_RIOT_ID.to_string()
    } else {
        let (game, tag) = parse_riot_id(trimmed_id).ok_or_else(|| {
            "Riot ID không hợp lệ. Vui lòng nhập dạng Ten#Tag (ví dụ: tducn#2111).".to_string()
        })?;
        format!("{game}#{tag}")
    };

    let mut cfg = state
        .riot_config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let new_region = match region.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(r) => normalize_platform(r).map_err(|e| e.to_string())?,
        None => cfg.region.clone(),
    };

    let identity_changed = !cfg.riot_id.eq_ignore_ascii_case(&canonical_id)
        || !cfg.region.eq_ignore_ascii_case(&new_region);
    cfg.riot_id = canonical_id;
    cfg.region = new_region;
    if clear_api_key == Some(true) {
        cfg.api_key = None;
    } else if let Some(key) = api_key {
        let trimmed_key = key.trim();
        if !trimmed_key.is_empty() {
            cfg.api_key = Some(trimmed_key.to_string());
        }
    }

    save_json_atomic(&riot_player_config_path(), &cfg).map_err(|e| e.to_string())?;
    let status_note = if clear_api_key == Some(true) {
        "Đã xóa API Key cá nhân — quay lại dùng Riot Proxy mặc định".to_string()
    } else {
        "Đã lưu cấu hình Riot ID".to_string()
    };
    *state.riot_config.lock().unwrap_or_else(|e| e.into_inner()) = cfg;
    if identity_changed {
        *state.riot_synced.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *state.match_history.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    *state
        .riot_status_message
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(status_note);

    Ok(publish_snapshot(&app, &state))
}

#[tauri::command]
async fn sync_riot_player(app: AppHandle) -> Result<OverlaySnapshot, String> {
    let guard = Arc::clone(&app.state::<AppState>().riot_sync_lock)
        .try_lock_owned()
        .map_err(|_| "Đang đồng bộ Riot API, vui lòng chờ hoàn tất".to_string())?;
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        let state = app.state::<AppState>();
        let sync_res = state.sync_riot_player_blocking();
        let snap = publish_snapshot(&app, &state);
        sync_res.map(|()| snap)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_match_history(state: State<'_, AppState>) -> MatchHistoryPayload {
    state.current_match_history()
}

#[tauri::command]
async fn refresh_match_history(
    app: AppHandle,
    count: Option<u8>,
) -> Result<MatchHistoryPayload, String> {
    let guard = Arc::clone(&app.state::<AppState>().match_sync_lock)
        .try_lock_owned()
        .map_err(|_| "Đang tải lịch sử trận từ Riot API, vui lòng chờ hoàn tất".to_string())?;
    let limit = count.unwrap_or(10);
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        app.state::<AppState>().refresh_match_history_blocking(limit)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn scan_augments_now(app: AppHandle, state: State<'_, AppState>) -> OverlaySnapshot {
    state.force_augment_scan.store(true, Ordering::Relaxed);
    state.poll_wake.notify_one();
    publish_snapshot(&app, &state)
}

#[tauri::command]
fn set_click_through(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, String> {
    apply_click_through(&app, &state, enabled)
}

#[tauri::command]
fn hide_overlay(app: AppHandle) -> Result<(), String> {
    hide_overlay_windows(&app)
}

#[tauri::command]
fn set_overlay_collapsed(app: AppHandle, collapsed: bool) -> Result<(), String> {
    let win = app
        .get_webview_window("overlay")
        .ok_or_else(|| "Overlay window not found".to_string())?;
    let scale = win.scale_factor().unwrap_or(1.0);
    let cur_w = win
        .inner_size()
        .map(|s| (s.width as f64 / scale).max(340.0))
        .unwrap_or(400.0);
    let target_h = if collapsed { 56.0 } else { 680.0 };
    win.set_size(LogicalSize::new(cur_w, target_h))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_debug_boxes(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> bool {
    state.debug_boxes.store(enabled, Ordering::Relaxed);
    let _ = publish_snapshot(&app, &state);
    enabled
}

#[tauri::command]
fn set_board_guide(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> bool {
    state.board_guide.store(enabled, Ordering::Relaxed);
    let _ = publish_snapshot(&app, &state);
    enabled
}

#[tauri::command]
async fn save_diagnostic_capture(app: AppHandle) -> Result<String, String> {
    let capture_excluded = app
        .state::<AppState>()
        .capture_excluded
        .load(Ordering::Relaxed);
    tokio::task::spawn_blocking(move || {
        let rect = win_overlay::find_tft_client_rect().ok_or_else(|| {
            "Chưa thấy cửa sổ TFT ở chế độ Borderless/Windowed để chụp mẫu".to_string()
        })?;
        let frame =
            win_overlay::capture_client_rect(rect, capture_excluded).map_err(|e| e.to_string())?;
        let dir = data_dir().join("captures");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let path = dir.join(format!("tft_sample_{}x{}_{}.png", rect.width, rect.height, ts));
        frame.save(&path).map_err(|e| e.to_string())?;
        Ok(path.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn diagnose_ocr(app: AppHandle) -> Result<OcrDiagnostic, String> {
    tokio::task::spawn_blocking(move || diagnose_ocr_state(&app.state::<AppState>()))
        .await
        .map_err(|e| e.to_string())
}

fn empty_ocr_diagnostic(
    window_found: bool,
    window_size: Option<(u32, u32)>,
    engine_ready: bool,
    message: String,
) -> OcrDiagnostic {
    OcrDiagnostic {
        window_found,
        window_size,
        engine_ready,
        latency_ms: 0,
        stage_text: String::new(),
        gold_text: String::new(),
        level_text: String::new(),
        trait_text: String::new(),
        inspect_text: String::new(),
        board_hex_count: 0,
        bench_count: 0,
        shop_texts: vec![],
        augment_texts: vec![],
        message,
    }
}

fn diagnose_ocr_state(state: &AppState) -> OcrDiagnostic {
    let engine_ready = matches!(state.ocr_engine.get(), Some(Ok(_)));
    let Some(rect) = win_overlay::find_tft_client_rect() else {
        return empty_ocr_diagnostic(
            false,
            None,
            engine_ready,
            "Chưa thấy cửa sổ trận TFT. Hãy mở trận TFT ở chế độ Borderless hoặc Windowed."
                .to_string(),
        );
    };

    let cal = &state.calibration;
    let capture_excluded = state.capture_excluded.load(Ordering::Relaxed);
    let frame = match win_overlay::capture_client_rect(rect, capture_excluded) {
        Ok(f) => f,
        Err(e) => {
            return empty_ocr_diagnostic(
                true,
                Some((rect.width, rect.height)),
                engine_ready,
                format!("Lỗi BitBlt capture: {e}"),
            );
        }
    };
    let (cv_hexes, cv_bench) = scan_board_and_bench_cv(&frame, cal);

    match state.ocr_engine.get() {
        Some(Ok(engine)) => match engine.scan_frame(&frame, cal) {
            Ok(res) => OcrDiagnostic {
                window_found: true,
                window_size: Some((rect.width, rect.height)),
                engine_ready: true,
                latency_ms: res.latency_ms,
                stage_text: res.stage_text,
                gold_text: res.gold_text,
                level_text: res.level_text,
                trait_text: res.trait_text,
                inspect_text: res.inspect_text,
                board_hex_count: cv_hexes.len(),
                bench_count: cv_bench.len(),
                shop_texts: res.shop_texts.to_vec(),
                augment_texts: res.augment_texts.to_vec(),
                message: "Chụp & chạy PaddleOCR + quét Bàn cờ thành công".to_string(),
            },
            Err(e) => empty_ocr_diagnostic(
                true,
                Some((rect.width, rect.height)),
                true,
                format!("Lỗi chạy OCR: {e}"),
            ),
        },
        Some(Err(err)) => empty_ocr_diagnostic(
            true,
            Some((rect.width, rect.height)),
            false,
            format!("Lỗi khởi tạo PaddleOCR: {err}"),
        ),
        None => empty_ocr_diagnostic(
            true,
            Some((rect.width, rect.height)),
            false,
            "PaddleOCR đang nạp model ONNX...".to_string(),
        ),
    }
}

#[tauri::command]
async fn sync_dataset(app: AppHandle) -> Result<CatalogSummary, String> {
    let guard = Arc::clone(&app.state::<AppState>().sync_lock)
        .try_lock_owned()
        .map_err(|_| "Đang đồng bộ dữ liệu, hãy chờ hoàn tất".to_string())?;
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        let state = app.state::<AppState>();
        let existing = state
            .catalog
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .dataset
            .clone();
        let updated = sync_latest_dataset(&existing).map_err(|e| e.to_string())?;
        save_json_atomic(&data_dir().join("dataset_vi.json"), &updated)
            .map_err(|e| e.to_string())?;
        {
            let mut catalog = state.catalog.write().unwrap_or_else(|e| e.into_inner());
            let mut pinned = state.pinned_slug.lock().unwrap_or_else(|e| e.into_inner());
            let updated = TftCatalog::from_dataset(updated);
            if pinned
                .as_deref()
                .is_some_and(|slug| updated.find_comp(slug).is_none())
            {
                *pinned = None;
            }
            *catalog = updated;
        }
        let _ = publish_snapshot(&app, &state);
        Ok(state.catalog_summary())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn spawn_polling_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick_count: u64 = 0;
        let mut next_delay = std::time::Duration::from_millis(650);
        let poll_wake = Arc::clone(&app.state::<AppState>().poll_wake);
        loop {
            tokio::select! {
                _ = tokio::time::sleep(next_delay) => {}
                _ = poll_wake.notified() => {}
            }
            let check_lcu = tick_count % 5 == 0;
            tick_count = tick_count.wrapping_add(1);
            let state = app.state::<AppState>();
            let poll_app = app.clone();
            let (generation, snap) = match tokio::task::spawn_blocking(move || {
                let state = poll_app.state::<AppState>();
                let (ticket, _) = state.state_cache.ticket();
                if check_lcu {
                    state.refresh_lcu_player();
                }
                let game = state.poll_once_state();
                state.state_cache.publish(ticket, game);
                (state.state_cache.ticket().0, state.build_snapshot())
            })
            .await
            {
                Ok(snap) => snap,
                Err(err) => {
                    log_window_error("Polling task", err);
                    continue;
                }
            };
            if state.state_cache.ticket().0 != generation {
                continue;
            }
            let win_rect = win_overlay::find_tft_client_rect();
            if state.state_cache.ticket().0 == generation {
                sync_spatial_hud(&app, &snap, win_rect);
                let _ = app.emit("overlay:snapshot", &snap);
            }
            let is_augment_window = !snap.state.augments.is_empty()
                || matches!((snap.state.round.stage, snap.state.round.round), (2, 1) | (3, 2) | (4, 2));
            next_delay = if is_augment_window {
                std::time::Duration::from_millis(350)
            } else if snap.state.window_attached {
                std::time::Duration::from_millis(650)
            } else {
                std::time::Duration::from_millis(1000)
            };
        }
    });
}

fn spawn_initial_riot_sync(app: AppHandle) {
    if !app.state::<AppState>().has_riot_api_access() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let sync_app = app.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let state = sync_app.state::<AppState>();
            let _ = state.sync_riot_player_blocking();
            let _ = publish_snapshot(&sync_app, &state);
            if state.current_match_history().matches.is_empty() {
                let _ = state.refresh_match_history_blocking(10);
            }
        })
        .await;
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::new();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state)
        .setup(|app| {
            configure_spatial_hud(app.handle());
            setup_tray_and_shortcuts(app.handle())?;
            spawn_polling_loop(app.handle().clone());
            spawn_initial_riot_sync(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "overlay" {
                    let _ = hide_overlay_windows(window.app_handle());
                } else if let Err(err) = window.hide() {
                    log_window_error("Close HUD", err);
                }
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_catalog_summary,
            custom_team_code,
            pin_comp,
            set_riot_player,
            sync_riot_player,
            get_match_history,
            refresh_match_history,
            scan_augments_now,
            set_click_through,
            hide_overlay,
            set_overlay_collapsed,
            set_debug_boxes,
            set_board_guide,
            save_diagnostic_capture,
            diagnose_ocr,
            sync_dataset,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TFT Overlay VN");
}

#[cfg(test)]
mod tests {
    use super::*;
    use tft_core::{DEFAULT_PLATFORM, LobbyPlayer};

    fn sample_synced() -> RiotApiSyncResult {
        RiotApiSyncResult {
            identity: PlayerIdentity {
                riot_id: "tducn#2111".to_string(),
                game_name: "tducn".to_string(),
                tag_line: "2111".to_string(),
                region: "vn2".to_string(),
                source: PlayerIdentitySource::RiotApi,
                puuid: Some("puuid-1".to_string()),
                tier: Some("DIAMOND".to_string()),
                rank: Some("II".to_string()),
                league_points: Some(64),
                wins: Some(40),
                losses: Some(32),
                in_active_game: Some(true),
                active_game_id: Some(777),
                api_key_configured: true,
                api_access_mode: "proxy".to_string(),
                status_message: Some("Đã đồng bộ Riot API".to_string()),
            },
            lobby_players: vec![
                LobbyPlayer {
                    riot_id: "tducn#2111".to_string(),
                    is_self: true,
                    is_dead: false,
                    hp: None,
                    level: None,
                    source: "riot_spectator".to_string(),
                },
                LobbyPlayer {
                    riot_id: "Enemy#VN2".to_string(),
                    is_self: false,
                    is_dead: false,
                    hp: None,
                    level: None,
                    source: "riot_spectator".to_string(),
                },
            ],
        }
    }

    #[test]
    fn merge_player_identity_respects_four_tier_priority() {
        let cfg = RiotPlayerConfig::default();
        let synced = sample_synced();
        let lcu = LcuDetectedPlayer {
            riot_id: "tducn#2111".to_string(),
            game_name: "tducn".to_string(),
            tag_line: "2111".to_string(),
            puuid: Some("puuid-1".to_string()),
        };

        let mut s4 = LiveGameState::disconnected();
        merge_player_identity(&mut s4, &cfg, None, None, None, false, "none");
        assert_eq!(s4.player.riot_id, "tducn#2111");
        assert_eq!(s4.player.region, "vn2");
        assert_eq!(s4.player.source, PlayerIdentitySource::PinnedDefault);
        assert!(s4.lobby_players.is_empty());

        let mut s3 = LiveGameState::disconnected();
        merge_player_identity(&mut s3, &cfg, None, Some(&synced), None, true, "proxy");
        assert_eq!(s3.player.source, PlayerIdentitySource::RiotApi);
        assert_eq!(s3.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s3.player.api_access_mode, "proxy");
        assert_eq!(s3.lobby_players.len(), 2);

        let mut s2 = LiveGameState::disconnected();
        merge_player_identity(&mut s2, &cfg, Some(&lcu), Some(&synced), None, true, "proxy");
        assert_eq!(s2.player.source, PlayerIdentitySource::LcuLockfile);
        assert_eq!(s2.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s2.lobby_players.len(), 2);

        let mut s1 = LiveGameState::disconnected();
        s1.live_api_connected = true;
        s1.player.riot_id = String::new();
        s1.lobby_players = vec![LobbyPlayer {
            riot_id: "tducn#2111".to_string(),
            is_self: true,
            is_dead: false,
            hp: Some(92),
            level: Some(7),
            source: "live_api".to_string(),
        }];
        merge_player_identity(&mut s1, &cfg, Some(&lcu), Some(&synced), None, true, "proxy");
        assert_eq!(s1.player.source, PlayerIdentitySource::LiveClientApi);
        assert_eq!(s1.player.riot_id, "tducn#2111");
        assert_eq!(s1.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s1.player.in_active_game, Some(true));
        assert_eq!(s1.lobby_players.len(), 1);
        assert_eq!(s1.lobby_players[0].source, "live_api");
        assert_eq!(s1.lobby_players[0].hp, Some(92));
    }

    #[test]
    fn merge_ocr_sidebar_updates_existing_hp_and_appends_new_players() {
        let mut lobby = vec![LobbyPlayer {
            riot_id: "tducn#2111".to_string(),
            is_self: true,
            is_dead: false,
            hp: None,
            level: Some(6),
            source: "live_api".to_string(),
        }];
        merge_ocr_sidebar_lobby(
            &mut lobby,
            &[
                ("tducn".to_string(), Some(88)),
                ("RivalVN".to_string(), Some(64)),
                ("Eliminated".to_string(), Some(0)),
            ],
            "tducn#2111",
        );
        assert_eq!(lobby.len(), 3);
        assert_eq!(lobby[0].hp, Some(88));
        assert_eq!(lobby[1].riot_id, "RivalVN");
        assert_eq!(lobby[1].hp, Some(64));
        assert_eq!(lobby[1].source, "ocr_sidebar");
        assert!(lobby[2].is_dead);
    }

    #[test]
    fn app_state_starts_live_with_standard_default_calibration() {
        let state = AppState::new();
        let snap = state.build_snapshot();
        assert_eq!(snap.state.source, DataSourceMode::Live);
        assert!(!snap.state.connected);
        assert_eq!(snap.calibration.offset_x, 0.0);
        assert_eq!(snap.calibration.scale_x, 1.0);
        assert!(!snap.state.player.riot_id.is_empty());
        assert!(!snap.state.player.region.is_empty());
    }

    #[test]
    fn riot_player_config_defaults_and_recovers_from_invalid_json() {
        let missing = std::env::temp_dir().join(format!(
            "tft_overlay_riot_cfg_test_{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);
        let default_cfg = load_riot_player_config(&missing);
        assert_eq!(default_cfg.riot_id, DEFAULT_RIOT_ID);
        assert_eq!(default_cfg.region, DEFAULT_PLATFORM);
        assert!(default_cfg.api_key.is_none());

        std::fs::write(&missing, "{corrupt json").unwrap();
        let recovered = load_riot_player_config(&missing);
        assert_eq!(recovered.riot_id, DEFAULT_RIOT_ID);
        assert_eq!(recovered.region, DEFAULT_PLATFORM);

        std::fs::write(
            &missing,
            r#"{"riotId":"tducn#2111","region":"VN2","apiKey":"RGAPI-test-123"}"#,
        )
        .unwrap();
        let loaded = load_riot_player_config(&missing);
        assert_eq!(loaded.riot_id, "tducn#2111");
        assert_eq!(loaded.region, "vn2");
        assert_eq!(loaded.api_key.as_deref(), Some("RGAPI-test-123"));
        let _ = std::fs::remove_file(&missing);
    }

    #[test]
    fn match_history_cache_loads_roundtrip_and_ignores_corrupt() {
        let path = std::env::temp_dir().join(format!(
            "tft_overlay_match_cache_test_{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        assert!(load_match_history_cache(&path).is_none());

        std::fs::write(&path, "not valid json").unwrap();
        assert!(load_match_history_cache(&path).is_none());

        let mut payload = MatchHistoryPayload::empty("tducn#2111", "vn2");
        payload.puuid = Some("puuid-1".to_string());
        payload.last_synced_ms = Some(1733700000000);
        save_json_atomic(&path, &payload).unwrap();
        let loaded = load_match_history_cache(&path).expect("load saved match cache");
        assert_eq!(loaded, payload);
        let _ = std::fs::remove_file(&path);
    }
}
