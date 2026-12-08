mod win_overlay;
mod state_cache;
use state_cache::StateCache;

use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tft_core::{
    AugmentChoiceState, AugmentInfo, BoardState, ChampionInfo, DataSourceMode, HudCalibration,
    ItemInfo, LiveApiPoll, LiveGameState, MetaComp, MockReader, OverlaySnapshot,
    RiotLiveApiClient, ShopSlotState, TftCatalog, TftOcrEngine, TraitInfo, advise_economy,
    annotate_augments, annotate_shop, build_augment_slots, build_board_state, build_shop_slots,
    evaluate_board_positioning, roll_odds_for_level, save_json_atomic, scan_board_and_bench_cv,
    suggest_comps, sync_latest_dataset,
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
    mock_reader: MockReader,
    ocr_engine: Arc<OnceLock<Result<TftOcrEngine, String>>>,
    state_cache: StateCache,
    sync_lock: Arc<tokio::sync::Mutex<()>>,
    pinned_slug: Mutex<Option<String>>,
    calibration: Mutex<HudCalibration>,
    click_through: AtomicBool,
    debug_boxes: AtomicBool,
    board_guide: AtomicBool,
    reattach: AtomicBool,
    force_augment_scan: AtomicBool,
}

impl AppState {
    fn new() -> Self {
        let dataset_path = data_dir().join("dataset_vi.json");
        let catalog = TftCatalog::load_with_override(Some(&dataset_path))
            .expect("bundled TFT Set 19 dataset must load");
        let calibration = load_calibration().unwrap_or_default();

        let ocr_engine = Arc::new(OnceLock::new());
        let ocr_clone = Arc::clone(&ocr_engine);
        std::thread::spawn(move || {
            let res = TftOcrEngine::new().map_err(|e| e.to_string());
            let _ = ocr_clone.set(res);
        });

        let mock_reader = MockReader::new();
        let initial = if cfg!(target_os = "windows") { LiveGameState::disconnected() } else { mock_reader.current() };
        Self {
            catalog: Arc::new(RwLock::new(catalog)),
            live_api: RiotLiveApiClient::new().ok(),
            mock_reader,
            ocr_engine,
            state_cache: StateCache::new(initial),
            sync_lock: Arc::new(tokio::sync::Mutex::new(())),
            pinned_slug: Mutex::new(None),
            calibration: Mutex::new(calibration),
            click_through: AtomicBool::new(false),
            debug_boxes: AtomicBool::new(false),
            board_guide: AtomicBool::new(true),
            reattach: AtomicBool::new(false),
            force_augment_scan: AtomicBool::new(false),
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

    fn set_mode(&self, mode: DataSourceMode) {
        let state = match mode {
            DataSourceMode::Mock => self.mock_reader.current(),
            DataSourceMode::Live => LiveGameState::disconnected(),
        };
        self.state_cache.reset(state);
        self.force_augment_scan.store(false, Ordering::Relaxed);
        self.reattach.store(true, Ordering::Relaxed);
    }

    fn build_snapshot(&self) -> OverlaySnapshot {
        let mut game_state = self.state_cache.snapshot();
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
        annotate_shop(&mut game_state.shop, &catalog, if actionable { pinned_comp.as_ref() } else { None });
        let stage_label = game_state.round.label();
        if actionable { annotate_augments(
            &mut game_state.augments,
            &catalog,
            &stage_label,
            pinned_comp.as_ref(),
        ); }
        if actionable {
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
        let calibration = self
            .calibration
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();

        OverlaySnapshot {
            state: game_state,
            economy,
            roll_odds,
            pinned_comp,
            suggested_comps,
            calibration,
            click_through: self.click_through.load(Ordering::Relaxed),
            debug_boxes: self.debug_boxes.load(Ordering::Relaxed),
            board_guide: self.board_guide.load(Ordering::Relaxed),
        }
    }

    fn poll_once_state(&self, mode: DataSourceMode) -> LiveGameState {
        if mode == DataSourceMode::Mock {
            return self.mock_reader.current();
        }

        let win_rect = win_overlay::find_tft_client_rect();
        let live_snap = match self.live_api.as_ref().map(RiotLiveApiClient::poll) {
            Some(LiveApiPoll::Snapshot(snapshot)) => Some(snapshot),
            Some(LiveApiPoll::OtherGame) if !win_rect.is_some_and(|rect| rect.standalone) => {
                return LiveGameState::disconnected();
            }
            _ => None,
        };
        let cal = self
            .calibration
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();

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
        if let Some(rect) = win_rect {
            if let Ok(frame) = win_overlay::capture_client_rect(rect) {
                let (cv_hexes, cv_bench) = scan_board_and_bench_cv(&frame, &cal);
                if let Some(Ok(engine)) = self.ocr_engine.get() {
                    let forced = self.force_augment_scan.swap(false, Ordering::Relaxed);
                    if let Ok(ocr_res) = engine.scan_live_frame(&frame, &cal, forced) {
                        ocr_active = ocr_res.round.is_some()
                            || ocr_res.gold.is_some()
                            || ocr_res.level.is_some()
                            || !cv_hexes.is_empty()
                            || ocr_res.shop_texts.iter().any(|s| !s.trim().is_empty());
                        ocr_round = ocr_res.round;
                        ocr_gold = ocr_res.gold;
                        ocr_level = ocr_res.level;
                        ocr_latency_ms = ocr_res.latency_ms;
                        let catalog = self.catalog.read().unwrap_or_else(|e| e.into_inner());
                        shop_slots = build_shop_slots(&ocr_res.shop_texts, &catalog);
                        augments = build_augment_slots(&ocr_res.augment_texts, &catalog);
                        let same_round = ocr_round.is_some() && ocr_round == Some(prev_state.round);
                        board = build_board_state(
                            Some(&prev_state.board),
                            same_round,
                            cv_hexes,
                            cv_bench,
                            &ocr_res.trait_text,
                            &ocr_res.inspect_text,
                            &catalog,
                        );
                        ocr_active = ocr_active
                            || !board.bench_slots.is_empty()
                            || !board.observed_traits.is_empty()
                            || board.inspected_unit.is_some();
                    } else if forced {
                        self.force_augment_scan.store(true, Ordering::Relaxed);
                    }
                } else {
                    board.occupied_hexes = cv_hexes;
                    board.bench_slots = cv_bench;
                }
            }
        }

        let live_connected = live_snap.is_some();
        let game_time_secs = live_snap.as_ref().map(|s| s.game_time_secs).unwrap_or(0.0);
        let round = ocr_round.unwrap_or_default();
        let gold = ocr_gold.or_else(|| live_snap.as_ref().and_then(|s| s.gold));
        let level = ocr_level.or_else(|| live_snap.as_ref().and_then(|s| s.level));
        let hp = live_snap.as_ref().and_then(|s| s.hp);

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
        }
    }
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("tft-overlay-vn")
}

fn calibration_path() -> PathBuf {
    data_dir().join("calibration.json")
}

fn load_calibration() -> Option<HudCalibration> {
    let raw = std::fs::read_to_string(calibration_path()).ok()?;
    let cal: HudCalibration = serde_json::from_str(&raw).ok()?;
    cal.validate().ok()?;
    Some(cal)
}

fn configure_spatial_hud(app: &AppHandle) {
    if let Some(hud) = app.get_webview_window("hud") {
        let _ = hud.set_ignore_cursor_events(true);
        #[cfg(target_os = "windows")]
        if let Ok(hwnd) = hud.hwnd() {
            win_overlay::apply_win32_noactivate_clickthrough(hwnd.0);
        }
    }
}

fn sync_spatial_hud(
    app: &AppHandle,
    snap: &OverlaySnapshot,
    win_rect: Option<win_overlay::TftWindowRect>,
) {
    let Some(hud) = app.get_webview_window("hud") else {
        return;
    };
    let dock_visible = app
        .get_webview_window("overlay")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(true);
    let has_items = snap.debug_boxes
        || !snap.state.augments.is_empty()
        || snap.state.shop.iter().any(|s| s.should_buy)
        || (snap.board_guide && snap.pinned_comp.is_some());
    let foreground_ok = win_rect.is_some_and(win_overlay::is_tft_or_self_foreground);

    if !win_overlay::should_show_spatial_hud(
        snap.state.source,
        dock_visible,
        foreground_ok,
        has_items,
    ) {
        if hud.is_visible().unwrap_or(false) {
            let _ = hud.hide();
        }
        return;
    }

    if let Some((x, y, w, h)) = win_rect.and_then(|r| r.hud_bounds()) {
        let _ = hud.set_position(PhysicalPosition::new(x, y));
        let _ = hud.set_size(PhysicalSize::new(w, h));
    } else if snap.state.source == DataSourceMode::Mock {
        if let Ok(Some(mon)) = hud.primary_monitor() {
            let _ = hud.set_position(*mon.position());
            let _ = hud.set_size(*mon.size());
        }
    }

    let _ = hud.set_ignore_cursor_events(true);
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = hud.hwnd() {
        win_overlay::apply_win32_noactivate_clickthrough(hwnd.0);
    }
    if !hud.is_visible().unwrap_or(false) {
        let _ = hud.show();
    }
}

fn publish_snapshot(app: &AppHandle, state: &AppState) -> OverlaySnapshot {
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
fn custom_team_code(state: State<'_, AppState>, set_number: u8, units: Vec<String>) -> Result<String, String> {
    state.catalog.read().unwrap_or_else(|e| e.into_inner())
        .custom_team_code(set_number, &units).map_err(|err| err.to_string())
}

#[tauri::command]
fn pin_comp(app: AppHandle, state: State<'_, AppState>, slug: Option<String>) -> Result<OverlaySnapshot, String> {
    if let Some(ref slug) = slug {
        if state.catalog.read().unwrap_or_else(|e| e.into_inner()).find_comp(slug).is_none() {
            return Err("Đội hình không còn tồn tại trong dữ liệu hiện tại".into());
        }
    }
    *state.pinned_slug.lock().unwrap_or_else(|e| e.into_inner()) = slug;
    Ok(publish_snapshot(&app, &state))
}

#[tauri::command]
fn set_source_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: DataSourceMode,
) -> OverlaySnapshot {
    state.set_mode(mode);
    publish_snapshot(&app, &state)
}

#[tauri::command]
fn step_mock_scenario(app: AppHandle, state: State<'_, AppState>) -> OverlaySnapshot {
    state.state_cache.reset(state.mock_reader.step());
    state.force_augment_scan.store(false, Ordering::Relaxed);
    publish_snapshot(&app, &state)
}

#[tauri::command]
fn scan_augments_now(app: AppHandle, state: State<'_, AppState>) -> OverlaySnapshot {
    state.force_augment_scan.store(true, Ordering::Relaxed);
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
fn hide_overlay(app: AppHandle) {
    if let Some(win) = app.get_webview_window("overlay") {
        let _ = win.hide();
    }
    if let Some(hud) = app.get_webview_window("hud") {
        let _ = hud.hide();
    }
}

#[tauri::command]
fn set_overlay_collapsed(app: AppHandle, collapsed: bool) -> Result<(), String> {
    let win = app.get_webview_window("overlay")
        .ok_or_else(|| "Overlay window not found".to_string())?;
    let scale = win.scale_factor().unwrap_or(1.0);
    let cur_w = win
        .inner_size()
        .map(|s| (s.width as f64 / scale).max(340.0))
        .unwrap_or(400.0);
    let target_h = if collapsed { 56.0 } else { 540.0 };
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
fn update_calibration(
    app: AppHandle, state: State<'_, AppState>, cal: HudCalibration,
) -> Result<OverlaySnapshot, String> {
    cal.validate().map_err(|e| e.to_string())?;
    {
        let mut current = state.calibration.lock().unwrap_or_else(|e| e.into_inner());
        save_json_atomic(&calibration_path(), &cal).map_err(|e| e.to_string())?;
        *current = cal;
        state.state_cache.invalidate();
    }
    Ok(publish_snapshot(&app, &state))
}

#[tauri::command]
fn reset_calibration(app: AppHandle, state: State<'_, AppState>) -> Result<OverlaySnapshot, String> {
    update_calibration(app, state, HudCalibration::default())
}

#[tauri::command]
async fn save_diagnostic_capture() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        let rect = win_overlay::find_tft_client_rect().ok_or_else(|| {
            "Chưa thấy cửa sổ TFT ở chế độ Borderless/Windowed để chụp mẫu".to_string()
        })?;
        let frame = win_overlay::capture_client_rect(rect).map_err(|e| e.to_string())?;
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
        .await.map_err(|e| e.to_string())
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
            "Chưa thấy cửa sổ trận TFT. Hãy mở trận TFT ở chế độ Borderless hoặc Windowed.".to_string(),
        );
    };

    let cal = state
        .calibration
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let frame = match win_overlay::capture_client_rect(rect) {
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
    let (cv_hexes, cv_bench) = scan_board_and_bench_cv(&frame, &cal);

    match state.ocr_engine.get() {
        Some(Ok(engine)) => match engine.scan_frame(&frame, &cal) {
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
    let guard = Arc::clone(&app.state::<AppState>().sync_lock).try_lock_owned()
        .map_err(|_| "Đang đồng bộ dữ liệu, hãy chờ hoàn tất".to_string())?;
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        let state = app.state::<AppState>();
        let existing = state.catalog.read().unwrap_or_else(|e| e.into_inner()).dataset.clone();
        let updated = sync_latest_dataset(&existing).map_err(|e| e.to_string())?;
        save_json_atomic(&data_dir().join("dataset_vi.json"), &updated).map_err(|e| e.to_string())?;
        {
            let mut catalog = state.catalog.write().unwrap_or_else(|e| e.into_inner());
            let mut pinned = state.pinned_slug.lock().unwrap_or_else(|e| e.into_inner());
            let updated = TftCatalog::from_dataset(updated);
            if pinned.as_deref().is_some_and(|slug| updated.find_comp(slug).is_none()) { *pinned = None; }
            *catalog = updated;
        }
        let _ = publish_snapshot(&app, &state);
        Ok(state.catalog_summary())
    }).await.map_err(|e| e.to_string())?
}

fn apply_click_through(app: &AppHandle, state: &AppState, enabled: bool) -> Result<bool, String> {
    let window = app
        .get_webview_window("overlay")
        .ok_or_else(|| "Overlay window not found".to_string())?;
    window
        .set_ignore_cursor_events(enabled)
        .map_err(|e| e.to_string())?;
    state.click_through.store(enabled, Ordering::Relaxed);
    let _ = publish_snapshot(app, state);
    Ok(enabled)
}

fn toggle_overlay_visibility(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("overlay") {
        if win.is_visible().unwrap_or(true) {
            let _ = win.hide();
            if let Some(hud) = app.get_webview_window("hud") {
                let _ = hud.hide();
            }
        } else {
            let _ = win.show();
            let state = app.state::<AppState>();
            sync_spatial_hud(app, &state.build_snapshot(), win_overlay::find_tft_client_rect());
        }
    }
}

fn setup_tray_and_shortcuts(app: &AppHandle) -> anyhow::Result<()> {
    let toggle_vis = MenuItem::with_id(app, "toggle_vis", "Ẩn / Hiện Overlay (Ctrl+Shift+T)", true, None::<&str>)?;
    let toggle_lock = MenuItem::with_id(app, "toggle_lock", "Bật / Tắt Xuyên Chuột (F9)", true, None::<&str>)?;
    let toggle_mock = MenuItem::with_id(app, "toggle_mock", "Đổi chế độ Live / Demo Mock", true, None::<&str>)?;
    let reset_pos = MenuItem::with_id(app, "reset_pos", "Đặt lại vị trí Overlay", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle_vis, &toggle_lock, &toggle_mock, &reset_pos, &quit])?;

    let mut tray_builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("TFT Overlay VN (F9: Khóa chuột | Ctrl+Shift+T: Ẩn/Hiện)")
        .on_menu_event(|app, event| {
            let state = app.state::<AppState>();
            match event.id.as_ref() {
                "toggle_vis" => toggle_overlay_visibility(app),
                "toggle_lock" => {
                    let cur = state.click_through.load(Ordering::Relaxed);
                    let _ = apply_click_through(app, &state, !cur);
                }
                "toggle_mock" => {
                    let mode = match state.state_cache.ticket().1 {
                        DataSourceMode::Live => DataSourceMode::Mock,
                        DataSourceMode::Mock => DataSourceMode::Live,
                    };
                    state.set_mode(mode);
                    let _ = publish_snapshot(app, &state);
                }
                "reset_pos" => {
                    if let Some(win) = app.get_webview_window("overlay") {
                        state.reattach.store(true, Ordering::Relaxed);
                        let rect = win_overlay::find_tft_client_rect();
                        let pos = rect.and_then(|r| r.overlay_position(None, None)).unwrap_or((16, 60));
                        let _ = win.set_position(PhysicalPosition::new(pos.0, pos.1));
                        let _ = win.show();
                        sync_spatial_hud(app, &state.build_snapshot(), rect);
                    }
                }
                "quit" => app.exit(0),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_overlay_visibility(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    }
    tray_builder.build(app)?;

    let f9 = Shortcut::new(None, Code::F9);
    let ctrl_shift_t = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyT);

    if let Err(err) = app.global_shortcut().on_shortcut(f9, |app, _shortcut, event| {
        if event.state == ShortcutState::Pressed {
            let state = app.state::<AppState>();
            let cur = state.click_through.load(Ordering::Relaxed);
            let _ = apply_click_through(app, &state, !cur);
        }
    }) {
        eprintln!("Warning: could not register F9 hotkey: {err}");
    }

    if let Err(err) = app
        .global_shortcut()
        .on_shortcut(ctrl_shift_t, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                toggle_overlay_visibility(app);
            }
        })
    {
        eprintln!("Warning: could not register Ctrl+Shift+T hotkey: {err}");
    }

    Ok(())
}

fn spawn_polling_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(900));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut origin = None;
        loop {
            ticker.tick().await;
            let state = app.state::<AppState>();
            let poll_app = app.clone();
            let (generation, snap) = match tokio::task::spawn_blocking(move || {
                let state = poll_app.state::<AppState>();
                let (ticket, mode) = state.state_cache.ticket();
                let game = state.poll_once_state(mode);
                state.state_cache.publish(ticket, game);
                (state.state_cache.ticket().0, state.build_snapshot())
            }).await {
                Ok(snap) => snap,
                Err(err) => { eprintln!("Polling failed: {err}"); continue; }
            };
            if state.state_cache.ticket().0 != generation { continue; }
            if state.reattach.swap(false, Ordering::Relaxed) { origin = None; }
            let win_rect = win_overlay::find_tft_client_rect();
            if snap.state.window_attached {
                if let Some(rect) = win_rect {
                    if let Some(win) = app.get_webview_window("overlay") {
                        if origin != Some((rect.left, rect.top)) {
                            let current = win.outer_position().ok().map(|p| (p.x, p.y));
                            if let Some((x, y)) = rect.overlay_position(origin, current) {
                                if win.set_position(PhysicalPosition::new(x, y)).is_ok() {
                                    origin = Some((rect.left, rect.top));
                                }
                            }
                        }
                    }
                }
            } else {
                origin = None;
            }

            if state.state_cache.ticket().0 == generation {
                sync_spatial_hud(&app, &snap, win_rect);
                let _ = app.emit("overlay:snapshot", &snap);
            }
        }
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
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                if window.label() == "overlay" {
                    if let Some(hud) = window.app_handle().get_webview_window("hud") {
                        let _ = hud.hide();
                    }
                }
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_catalog_summary,
            custom_team_code,
            pin_comp,
            set_source_mode,
            step_mock_scenario,
            scan_augments_now,
            set_click_through,
            hide_overlay,
            set_overlay_collapsed,
            set_debug_boxes,
            set_board_guide,
            update_calibration,
            reset_calibration,
            save_diagnostic_capture,
            diagnose_ocr,
            sync_dataset,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TFT Overlay VN");
}
