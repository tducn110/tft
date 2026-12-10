mod commands;
mod diagnostics;
mod frame_scan;
mod gep_server;
mod match_session;
mod poll;
mod riot_state;
mod riot_sync;
mod state_cache;
mod win_overlay;
mod window_manager;
mod workers;

use match_session::{
    MatchSession, ObservationInputs, now_epoch_ms, plan_live_ocr_phase, resolve_self_hp,
};
use riot_state::{
    RiotPlayerConfig, data_dir, load_match_history_cache, load_riot_player_config,
    match_history_cache_path, merge_ocr_sidebar_lobby, merge_player_identity,
    riot_player_config_path,
};
use riot_sync::spawn_initial_riot_sync;
use serde::Serialize;
use state_cache::StateCache;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State};
use tft_core::{
    AugmentChoiceState, AugmentInfo, BoardIdentityContext, BoardOwner, BoardScanStatus, BoardState,
    ChampionInfo, DEFAULT_RIOT_ID, DataSourceMode, FramePerformance, GepSnapshot, HudCalibration,
    ItemInfo, LcuDetectedPlayer, LiveApiPoll, LiveGameState, MatchHistoryPayload, MetaComp,
    OcrScanRequest, OverlaySnapshot, PlayerIdentity, PlayerIdentitySource, ResolvedLayout,
    RiotApiClient, RiotApiSyncResult, RiotLiveApiClient, SceneKind, ShopSlotState, TftCatalog,
    TftOcrEngine, TraitInfo, Tuning, VisualCalibrator, advise_economy, annotate_augments,
    annotate_shop_with_copies, build_augment_slots, build_board_state_with_identity,
    build_shop_slots, classify_scene, detect_augment_modal_cv_resolved, detect_lcu_player,
    evaluate_board_positioning, is_usable_game_frame, load_anchor_templates, normalize_platform,
    parse_lobby_sidebar_text, parse_riot_id, resolve_cursor_slot_in_layout, roll_odds_for_level,
    save_json_atomic, scan_board_and_bench_cv, scan_board_and_bench_detailed,
    scan_item_bench_slots_cv, suggest_comps, sync_latest_dataset, write_diagnostic_bundle,
};
use window_manager::{
    apply_click_through, configure_spatial_hud, hide_overlay_windows, log_window_error,
    setup_tray_and_shortcuts, sync_spatial_hud,
};
use workers::{spawn_live_api_worker, spawn_polling_loop};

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

pub struct AppState {
    catalog: Arc<RwLock<TftCatalog>>,
    latest_live_api: Arc<Mutex<(Instant, LiveApiPoll)>>,
    tuning: Tuning,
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
    calibrator: VisualCalibrator,
    match_session: Mutex<MatchSession>,
    capture_buffer: Mutex<win_overlay::CaptureBuffer>,
    last_resolved_layout: Mutex<Option<ResolvedLayout>>,
    locked_layout: Mutex<Option<ResolvedLayout>>,
    last_panel_texts: Mutex<(String, String)>,
    ticks_since_full_scan: AtomicU64,
    pub(crate) click_through: AtomicBool,
    pub(crate) debug_boxes: AtomicBool,
    pub(crate) board_guide: AtomicBool,
    pub(crate) overlays_hidden: AtomicBool,
    pub(crate) capture_excluded: AtomicBool,
    pub(crate) force_augment_scan: AtomicBool,
    pub(crate) poll_wake: Arc<tokio::sync::Notify>,
    /// Latest GEP snapshot pushed by the Overwolf bridge plugin (127.0.0.1 ingest).
    pub(crate) gep: Arc<Mutex<GepSnapshot>>,
}

impl AppState {
    fn new() -> Self {
        let dataset_path = data_dir().join("dataset_vi.json");
        let catalog = TftCatalog::load_with_override(Some(&dataset_path))
            .expect("bundled TFT Set 19 dataset must load");
        let tuning = Tuning::load(&data_dir().join("tuning.json"));
        let calibration = calibration_from_tuning(&tuning);
        let anchors = load_anchor_templates(&data_dir().join("anchors"));
        let riot_config = load_riot_player_config(&riot_player_config_path());
        let match_history = load_match_history_cache(&match_history_cache_path());

        let ocr_engine = Arc::new(OnceLock::new());
        let ocr_clone = Arc::clone(&ocr_engine);
        let ocr_tuning = tuning.clone();
        std::thread::spawn(move || {
            let res = TftOcrEngine::new_with_tuning(ocr_tuning).map_err(|e| e.to_string());
            match &res {
                Ok(engine) => window_manager::log_window_error("ocr_init", engine.backend_label()),
                Err(err) => window_manager::log_window_error("ocr_init_err", err),
            }
            let _ = ocr_clone.set(res);
        });

        Self {
            catalog: Arc::new(RwLock::new(catalog)),
            latest_live_api: Arc::new(Mutex::new((Instant::now(), LiveApiPoll::Unavailable))),
            match_session: Mutex::new(MatchSession::with_tuning(tuning.clone())),
            tuning,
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
            calibrator: VisualCalibrator::with_templates(anchors),
            capture_buffer: Mutex::new(win_overlay::CaptureBuffer::default()),
            last_resolved_layout: Mutex::new(None),
            locked_layout: Mutex::new(None),
            last_panel_texts: Mutex::new((String::new(), String::new())),
            ticks_since_full_scan: AtomicU64::new(0),
            click_through: AtomicBool::new(false),
            debug_boxes: AtomicBool::new(false),
            board_guide: AtomicBool::new(true),
            overlays_hidden: AtomicBool::new(false),
            capture_excluded: AtomicBool::new(false),
            force_augment_scan: AtomicBool::new(false),
            poll_wake: Arc::new(tokio::sync::Notify::new()),
            gep: Arc::new(Mutex::new(GepSnapshot::new())),
        }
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
            let config = self
                .riot_config
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let lcu = self
                .lcu_player
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let synced = self
                .riot_synced
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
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
        annotate_shop_with_copies(
            &mut game_state.shop,
            &catalog,
            if actionable {
                pinned_comp.as_ref()
            } else {
                None
            },
            &game_state.board.champion_copies,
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
                game_state.board.positioning = Some(evaluate_board_positioning(
                    &game_state.board,
                    comp,
                    &catalog,
                ));
            } else {
                game_state.board.positioning = None;
            }
        } else {
            game_state.board.positioning = None;
        }
        let suggested_comps = suggest_comps(&game_state, &catalog, 3);
        let economy = advise_economy(&game_state, pinned_comp.as_ref());
        let roll_odds = game_state.level.map(roll_odds_for_level);
        let resolved_layout = self
            .last_resolved_layout
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .or_else(|| {
                ResolvedLayout::from_prior(
                    game_state.window_size.unwrap_or((1920, 1080)),
                    &self.calibration,
                )
            });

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
            resolved_layout,
        }
    }
}

pub(crate) fn publish_snapshot(app: &AppHandle, state: &AppState) -> OverlaySnapshot {
    let snap = state.build_snapshot();
    sync_spatial_hud(app, &snap, win_overlay::find_tft_client_rect());
    let _ = app.emit("overlay:snapshot", &snap);
    snap
}

fn calibration_from_tuning(tuning: &Tuning) -> HudCalibration {
    HudCalibration {
        offset_x: tuning.offset_x,
        offset_y: tuning.offset_y,
        scale_x: tuning.scale_x,
        scale_y: tuning.scale_y,
        ..HudCalibration::default()
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    Tuning::write_default_if_missing(&data_dir().join("tuning.json"));
    let app_state = AppState::new();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state)
        .setup(|app| {
            configure_spatial_hud(app.handle());
            setup_tray_and_shortcuts(app.handle())?;
            spawn_live_api_worker(Arc::clone(&app.state::<AppState>().latest_live_api));
            spawn_polling_loop(app.handle().clone());
            spawn_initial_riot_sync(app.handle().clone());
            let gep_state = Arc::clone(&app.state::<AppState>().gep);
            if let Err(err) = gep_server::spawn_gep_server(gep_state) {
                window_manager::log_window_error("gep_server_bind", err);
            }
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
            commands::get_snapshot,
            commands::get_catalog_summary,
            commands::custom_team_code,
            commands::pin_comp,
            riot_sync::set_riot_player,
            riot_sync::sync_riot_player,
            riot_sync::get_match_history,
            riot_sync::refresh_match_history,
            commands::scan_augments_now,
            commands::set_click_through,
            commands::hide_overlay,
            commands::set_overlay_collapsed,
            commands::set_debug_boxes,
            commands::set_board_guide,
            diagnostics::save_diagnostic_capture,
            diagnostics::diagnose_ocr,
            commands::sync_dataset,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TFT Overlay VN");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuning_offsets_reach_the_hud_calibration_used_for_cropping() {
        let default = calibration_from_tuning(&Tuning::default());
        assert_eq!(
            (default.offset_x, default.scale_x, default.scale_y),
            (0.0, 1.0, 1.0)
        );
        let shifted = calibration_from_tuning(&Tuning {
            offset_x: 0.05,
            scale_y: 1.1,
            ..Tuning::default()
        });
        assert_eq!((shifted.offset_x, shifted.scale_y), (0.05, 1.1));
        assert_eq!(
            shifted.gold, default.gold,
            "only the global offset/scale change, not the per-field rects"
        );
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
}
