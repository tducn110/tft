mod win_overlay;
#[allow(dead_code)]
mod state_cache;
use state_cache::StateCache;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tft_core::{
    AugmentChoiceState, AugmentInfo, BoardState, ChampionInfo, DEFAULT_PLATFORM, DEFAULT_RIOT_ID,
    DataSourceMode, HudCalibration, ItemInfo, LcuDetectedPlayer, LiveApiPoll, LiveGameState,
    MatchHistoryPayload, MetaComp, OverlaySnapshot, PlayerIdentity, PlayerIdentitySource,
    RiotApiClient, RiotApiSyncResult, RiotLiveApiClient, ShopSlotState, TftCatalog, TftOcrEngine,
    TraitInfo, advise_economy, annotate_augments, annotate_shop, build_augment_slots,
    build_board_state, build_shop_slots, detect_lcu_player, evaluate_board_positioning,
    normalize_platform, parse_riot_id, roll_odds_for_level, save_json_atomic,
    scan_board_and_bench_cv, suggest_comps, sync_latest_dataset,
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

fn default_riot_id_string() -> String {
    DEFAULT_RIOT_ID.to_string()
}

fn default_platform_string() -> String {
    DEFAULT_PLATFORM.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RiotPlayerConfig {
    #[serde(default = "default_riot_id_string")]
    riot_id: String,
    #[serde(default = "default_platform_string")]
    region: String,
    #[serde(default)]
    api_key: Option<String>,
}

impl Default for RiotPlayerConfig {
    fn default() -> Self {
        Self {
            riot_id: DEFAULT_RIOT_ID.to_string(),
            region: DEFAULT_PLATFORM.to_string(),
            api_key: None,
        }
    }
}

impl RiotPlayerConfig {
    fn effective_api_key(&self) -> Option<String> {
        self.api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| {
                std::env::var("RIOT_API_KEY")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
    }

    fn has_riot_api_access(&self) -> bool {
        self.effective_api_key().is_some()
            || std::env::var("TFT_RIOT_PROXY_URL").ok().is_some_and(|url| !url.trim().is_empty())
            || option_env!("TFT_RIOT_PROXY_URL").is_some_and(|url| !url.trim().is_empty())
    }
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
    click_through: AtomicBool,
    debug_boxes: AtomicBool,
    board_guide: AtomicBool,
    overlays_hidden: AtomicBool,
    force_augment_scan: AtomicBool,
}

impl AppState {
    fn new() -> Self {
        let dataset_path = data_dir().join("dataset_vi.json");
        let catalog = TftCatalog::load_with_override(Some(&dataset_path))
            .expect("bundled TFT Set 19 dataset must load");
        // Always use built-in standard 16:9 / 1920x1080 TFT coordinates (no stale manual overrides).
        let calibration = HudCalibration::default();
        let riot_config = load_riot_player_config(&riot_player_config_path());
        let match_history = load_match_history_cache(&match_history_cache_path());

        let ocr_engine = Arc::new(OnceLock::new());
        let ocr_clone = Arc::clone(&ocr_engine);
        std::thread::spawn(move || {
            let res = TftOcrEngine::new().map_err(|e| e.to_string());
            let _ = ocr_clone.set(res);
        });

        // Always start in Live mode on all operating systems (Demo/Mock mode removed from runtime).
        let initial = LiveGameState::disconnected();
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
            state_cache: StateCache::new(initial),
            sync_lock: Arc::new(tokio::sync::Mutex::new(())),
            riot_sync_lock: Arc::new(tokio::sync::Mutex::new(())),
            match_sync_lock: Arc::new(tokio::sync::Mutex::new(())),
            pinned_slug: Mutex::new(None),
            calibration,
            click_through: AtomicBool::new(false),
            debug_boxes: AtomicBool::new(false),
            board_guide: AtomicBool::new(true),
            overlays_hidden: AtomicBool::new(false),
            force_augment_scan: AtomicBool::new(false),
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

    fn build_snapshot(&self) -> OverlaySnapshot {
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
            let api_key_configured = config.has_riot_api_access();
            merge_player_identity(
                &mut game_state,
                &config,
                lcu.as_ref(),
                synced.as_ref(),
                status_msg.as_deref(),
                api_key_configured,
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
        if let Some(rect) = win_rect {
            if let Ok(frame) = win_overlay::capture_client_rect(rect) {
                let (cv_hexes, cv_bench) = scan_board_and_bench_cv(&frame, cal);
                if let Some(Ok(engine)) = self.ocr_engine.get() {
                    let forced = self.force_augment_scan.swap(false, Ordering::Relaxed);
                    if let Ok(ocr_res) = engine.scan_live_frame(&frame, cal, forced) {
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

        let mut player = PlayerIdentity::pinned_default();
        let mut lobby_players = Vec::new();
        if let Some(snap) = live_snap {
            player.source = PlayerIdentitySource::LiveClientApi;
            player.riot_id = snap.active_player_name;
            lobby_players = snap.lobby_players;
        }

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

fn matches_synced_player(
    synced: &RiotApiSyncResult,
    riot_id: &str,
    game_name: &str,
    puuid: Option<&str>,
) -> bool {
    if let Some(p) = puuid {
        if !p.is_empty() && synced.identity.puuid.as_deref() == Some(p) {
            return true;
        }
    }
    if synced.identity.riot_id.eq_ignore_ascii_case(riot_id) {
        return true;
    }
    !riot_id.contains('#')
        && !game_name.is_empty()
        && synced.identity.game_name.eq_ignore_ascii_case(game_name)
}

fn apply_synced_stats(target: &mut PlayerIdentity, synced: &RiotApiSyncResult) {
    if target.puuid.is_none() {
        target.puuid = synced.identity.puuid.clone();
    }
    target.tier = synced.identity.tier.clone();
    target.rank = synced.identity.rank.clone();
    target.league_points = synced.identity.league_points;
    target.wins = synced.identity.wins;
    target.losses = synced.identity.losses;
    if target.in_active_game.is_none() {
        target.in_active_game = synced.identity.in_active_game;
    }
    if target.active_game_id.is_none() {
        target.active_game_id = synced.identity.active_game_id;
    }
}

/// Merge player identity & lobby roster using priority:
/// 1. Live Client API (`127.0.0.1:2999`)
/// 2. LCU lockfile auto-detection
/// 3. Official Riot Games REST API synced profile & spectator lobby
/// 4. Pinned default (`tducn#2111` on `vn2`, or user-configured Riot ID)
fn merge_player_identity(
    game_state: &mut LiveGameState,
    config: &RiotPlayerConfig,
    lcu: Option<&LcuDetectedPlayer>,
    synced: Option<&RiotApiSyncResult>,
    status_message: Option<&str>,
    api_key_configured: bool,
) {
    let (cfg_game, cfg_tag) = parse_riot_id(&config.riot_id)
        .unwrap_or_else(|| ("tducn".to_string(), "2111".to_string()));
    let cfg_riot_id = format!("{cfg_game}#{cfg_tag}");
    let cfg_region = normalize_platform(&config.region)
        .unwrap_or_else(|_| DEFAULT_PLATFORM.to_string());

    // Priority 1: Live Client API (in active TFT match)
    if game_state.live_api_connected {
        let raw_name = game_state.player.riot_id.trim().to_string();
        let (riot_id, game_name, tag_line) = if raw_name.is_empty() {
            (cfg_riot_id.clone(), cfg_game.clone(), cfg_tag.clone())
        } else if let Some((g, t)) = parse_riot_id(&raw_name) {
            (format!("{g}#{t}"), g, t)
        } else if raw_name.eq_ignore_ascii_case(&cfg_game) {
            (cfg_riot_id.clone(), cfg_game.clone(), cfg_tag.clone())
        } else {
            (raw_name.clone(), raw_name, String::new())
        };

        let mut identity = PlayerIdentity {
            riot_id,
            game_name,
            tag_line,
            region: cfg_region,
            source: PlayerIdentitySource::LiveClientApi,
            puuid: None,
            tier: None,
            rank: None,
            league_points: None,
            wins: None,
            losses: None,
            in_active_game: Some(true),
            active_game_id: None,
            api_key_configured,
            status_message: status_message.map(str::to_string),
        };
        if let Some(s) = synced {
            if matches_synced_player(s, &identity.riot_id, &identity.game_name, None) {
                apply_synced_stats(&mut identity, s);
                if game_state.lobby_players.is_empty() && !s.lobby_players.is_empty() {
                    game_state.lobby_players = s.lobby_players.clone();
                }
            }
        }
        game_state.player = identity;
        return;
    }

    // Priority 2: LCU Lockfile detected player
    if let Some(lcu_player) = lcu {
        let mut identity = PlayerIdentity {
            riot_id: lcu_player.riot_id.clone(),
            game_name: lcu_player.game_name.clone(),
            tag_line: lcu_player.tag_line.clone(),
            region: cfg_region,
            source: PlayerIdentitySource::LcuLockfile,
            puuid: lcu_player.puuid.clone(),
            tier: None,
            rank: None,
            league_points: None,
            wins: None,
            losses: None,
            in_active_game: None,
            active_game_id: None,
            api_key_configured,
            status_message: status_message.map(str::to_string),
        };
        if let Some(s) = synced {
            if matches_synced_player(
                s,
                &identity.riot_id,
                &identity.game_name,
                identity.puuid.as_deref(),
            ) {
                apply_synced_stats(&mut identity, s);
                if identity.status_message.is_none() {
                    identity.status_message = s.identity.status_message.clone();
                }
                game_state.lobby_players = s.lobby_players.clone();
            } else {
                game_state.lobby_players.clear();
            }
        } else {
            game_state.lobby_players.clear();
        }
        game_state.player = identity;
        return;
    }

    // Priority 3: Official Riot API synced profile + spectator lobby
    if let Some(s) = synced {
        if s.identity.riot_id.eq_ignore_ascii_case(&cfg_riot_id)
            && s.identity.region.eq_ignore_ascii_case(&cfg_region)
        {
            let mut identity = s.identity.clone();
            identity.api_key_configured = api_key_configured;
            if let Some(msg) = status_message {
                identity.status_message = Some(msg.to_string());
            }
            game_state.player = identity;
            game_state.lobby_players = s.lobby_players.clone();
            return;
        }
    }

    // Priority 4: Pinned default (`tducn#2111` on `vn2`) or configured Riot ID
    game_state.player = PlayerIdentity {
        riot_id: cfg_riot_id,
        game_name: cfg_game,
        tag_line: cfg_tag,
        region: cfg_region,
        source: PlayerIdentitySource::PinnedDefault,
        puuid: None,
        tier: None,
        rank: None,
        league_points: None,
        wins: None,
        losses: None,
        in_active_game: None,
        active_game_id: None,
        api_key_configured,
        status_message: status_message.map(str::to_string),
    };
    game_state.lobby_players.clear();
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("tft-overlay-vn")
}

fn riot_player_config_path() -> PathBuf {
    data_dir().join("riot_player.json")
}

fn match_history_cache_path() -> PathBuf {
    data_dir().join("match_history_cache.json")
}

fn load_match_history_cache(path: &Path) -> Option<MatchHistoryPayload> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<MatchHistoryPayload>(&raw).ok()
}

fn load_riot_player_config(path: &Path) -> RiotPlayerConfig {
    let Some(raw) = std::fs::read_to_string(path).ok() else {
        return RiotPlayerConfig::default();
    };
    let Ok(mut cfg) = serde_json::from_str::<RiotPlayerConfig>(&raw) else {
        return RiotPlayerConfig::default();
    };
    if let Some((g, t)) = parse_riot_id(&cfg.riot_id) {
        cfg.riot_id = format!("{g}#{t}");
    } else {
        cfg.riot_id = DEFAULT_RIOT_ID.to_string();
    }
    cfg.region = normalize_platform(&cfg.region).unwrap_or_else(|_| DEFAULT_PLATFORM.to_string());
    cfg.api_key = cfg
        .api_key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    cfg
}

fn log_window_error(context: &str, err: impl std::fmt::Display) {
    use std::io::Write;
    eprintln!("{context}: {err}");
    let dir = data_dir();
    if std::fs::create_dir_all(&dir).is_err() { return; }
    let path = dir.join("overlay-runtime.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs()).unwrap_or_default();
        let _ = writeln!(file, "{now} {context}: {err}");
    }
}

fn configure_spatial_hud(app: &AppHandle) {
    if let Some(hud) = app.get_webview_window("hud") {
        if let Err(err) = hud.set_ignore_cursor_events(true) {
            log_window_error("HUD click-through setup", err);
        }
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
    let state = app.state::<AppState>();
    let overlays_enabled = !state.overlays_hidden.load(Ordering::Relaxed);
    let has_items = snap.debug_boxes
        || !snap.state.augments.is_empty()
        || snap.state.shop.iter().any(|s| s.should_buy)
        || (snap.board_guide && snap.pinned_comp.is_some()
            && snap.state.augments.is_empty()
            && snap.state.board.positioning.as_ref().is_some_and(|p| !p.markers.is_empty()));
    let foreground_ok = win_rect.is_some_and(win_overlay::is_tft_foreground);

    if !win_overlay::should_show_spatial_hud(
        snap.state.source,
        overlays_enabled,
        foreground_ok,
        has_items,
    ) {
        if hud.is_visible().unwrap_or(true) {
            if let Err(err) = hud.hide() { log_window_error("HUD hide", err); }
        }
        return;
    }

    if let Some((x, y, w, h)) = win_rect.and_then(|r| r.hud_bounds()) {
        let pos = PhysicalPosition::new(x, y);
        let size = PhysicalSize::new(w, h);
        if hud.outer_position().ok() != Some(pos) {
            if let Err(err) = hud.set_position(pos) { log_window_error("HUD position", err); return; }
        }
        if hud.inner_size().ok() != Some(size) {
            if let Err(err) = hud.set_size(size) { log_window_error("HUD size", err); return; }
        }
    }

    if let Err(err) = hud.set_ignore_cursor_events(true) {
        log_window_error("HUD click-through", err);
        return;
    }
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = hud.hwnd() {
        win_overlay::apply_win32_noactivate_clickthrough(hwnd.0);
    }
    if !hud.is_visible().unwrap_or(false) {
        if state.overlays_hidden.load(Ordering::Relaxed) { return; }
        if let Err(err) = hud.show() { log_window_error("HUD show", err); }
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
    if let Some(key) = api_key {
        let trimmed_key = key.trim();
        if !trimmed_key.is_empty() {
            cfg.api_key = Some(trimmed_key.to_string());
        }
    }

    save_json_atomic(&riot_player_config_path(), &cfg).map_err(|e| e.to_string())?;
    *state.riot_config.lock().unwrap_or_else(|e| e.into_inner()) = cfg;
    if identity_changed {
        *state.riot_synced.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *state.match_history.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    *state
        .riot_status_message
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some("Đã lưu cấu hình Riot ID".to_string());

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

fn hide_overlay_windows(app: &AppHandle) -> Result<(), String> {
    app.state::<AppState>().overlays_hidden.store(true, Ordering::Relaxed);
    let mut errors = Vec::new();
    for label in ["overlay", "hud"] {
        if let Some(window) = app.get_webview_window(label) {
            if let Err(err) = window.hide() {
                log_window_error(label, &err);
                errors.push(format!("{label}: {err}"));
            }
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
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
    let state = app.state::<AppState>();
    if !state.overlays_hidden.load(Ordering::Relaxed) {
        let _ = hide_overlay_windows(app);
    } else if let Some(win) = app.get_webview_window("overlay") {
        match win.show() {
            Ok(()) => {
                state.overlays_hidden.store(false, Ordering::Relaxed);
                sync_spatial_hud(app, &state.build_snapshot(), win_overlay::find_tft_client_rect());
            }
            Err(err) => log_window_error("Dock show", err),
        }
    }
}

fn setup_tray_and_shortcuts(app: &AppHandle) -> anyhow::Result<()> {
    let toggle_vis = MenuItem::with_id(
        app,
        "toggle_vis",
        "Ẩn / Hiện Overlay (Ctrl+Shift+T)",
        true,
        None::<&str>,
    )?;
    let toggle_lock = MenuItem::with_id(
        app,
        "toggle_lock",
        "Bật / Tắt Xuyên Chuột (F9)",
        true,
        None::<&str>,
    )?;
    let reset_pos = MenuItem::with_id(
        app,
        "reset_pos",
        "Đặt lại vị trí Overlay",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle_vis, &toggle_lock, &reset_pos, &quit])?;

    let mut tray_builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("TFT Overlay VN (F9: Khóa chuột | Ctrl+Shift+T: Ẩn/Hiện)")
        .on_menu_event(|app, event| {
            let state = app.state::<AppState>();
            match event.id.as_ref() {
                "toggle_vis" => toggle_overlay_visibility(app),
                "toggle_lock" => {
                    let cur = state.click_through.load(Ordering::Relaxed);
                    if let Err(err) = apply_click_through(app, &state, !cur) {
                        log_window_error("Tray click-through", err);
                    }
                }
                "reset_pos" => {
                    if let Some(win) = app.get_webview_window("overlay") {
                        if let Err(err) = win.center() { log_window_error("Dock reset position", err); }
                        if let Err(err) = win.show() {
                            log_window_error("Dock reset show", err);
                        } else {
                            state.overlays_hidden.store(false, Ordering::Relaxed);
                            sync_spatial_hud(app, &state.build_snapshot(), win_overlay::find_tft_client_rect());
                        }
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

    if let Err(err) = app
        .global_shortcut()
        .on_shortcut(f9, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let state = app.state::<AppState>();
                let cur = state.click_through.load(Ordering::Relaxed);
                if let Err(err) = apply_click_through(app, &state, !cur) {
                    log_window_error("F9 click-through", err);
                }
            }
        })
    {
        log_window_error("Register F9 hotkey", err);
    }

    if let Err(err) = app
        .global_shortcut()
        .on_shortcut(ctrl_shift_t, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                toggle_overlay_visibility(app);
            }
        })
    {
        log_window_error("Register Ctrl+Shift+T hotkey", err);
    }

    Ok(())
}

fn spawn_polling_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(900));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut tick_count: u64 = 0;
        loop {
            ticker.tick().await;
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
                    eprintln!("Polling failed: {err}");
                    continue;
                }
            };
            if state.state_cache.ticket().0 != generation {
                continue;
            }
            // Only the spatial HUD follows the game. The dock is user-positioned.
            let win_rect = win_overlay::find_tft_client_rect();

            if state.state_cache.ticket().0 == generation {
                sync_spatial_hud(&app, &snap, win_rect);
                let _ = app.emit("overlay:snapshot", &snap);
            }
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
    use tft_core::LobbyPlayer;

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
                status_message: Some("Đã đồng bộ Riot API".to_string()),
            },
            lobby_players: vec![
                LobbyPlayer {
                    riot_id: "tducn#2111".to_string(),
                    is_self: true,
                    is_dead: false,
                    level: None,
                    source: "riot_spectator".to_string(),
                },
                LobbyPlayer {
                    riot_id: "Enemy#VN2".to_string(),
                    is_self: false,
                    is_dead: false,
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

        // 4. Pinned default when nothing is connected or synced
        let mut s4 = LiveGameState::disconnected();
        merge_player_identity(&mut s4, &cfg, None, None, None, false);
        assert_eq!(s4.player.riot_id, "tducn#2111");
        assert_eq!(s4.player.region, "vn2");
        assert_eq!(s4.player.source, PlayerIdentitySource::PinnedDefault);
        assert!(s4.lobby_players.is_empty());

        // 3. Riot API synced profile + spectator lobby
        let mut s3 = LiveGameState::disconnected();
        merge_player_identity(&mut s3, &cfg, None, Some(&synced), None, true);
        assert_eq!(s3.player.source, PlayerIdentitySource::RiotApi);
        assert_eq!(s3.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s3.lobby_players.len(), 2);

        // 2. LCU lockfile preserves matching Riot API rank & spectator lobby
        let mut s2 = LiveGameState::disconnected();
        merge_player_identity(&mut s2, &cfg, Some(&lcu), Some(&synced), None, true);
        assert_eq!(s2.player.source, PlayerIdentitySource::LcuLockfile);
        assert_eq!(s2.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s2.lobby_players.len(), 2);

        // 1. Live Client API takes highest priority, fills blank name from pinned default, preserves rank
        let mut s1 = LiveGameState::disconnected();
        s1.live_api_connected = true;
        s1.player.riot_id = String::new();
        s1.lobby_players = vec![LobbyPlayer {
            riot_id: "tducn#2111".to_string(),
            is_self: true,
            is_dead: false,
            level: Some(7),
            source: "live_api".to_string(),
        }];
        merge_player_identity(&mut s1, &cfg, Some(&lcu), Some(&synced), None, true);
        assert_eq!(s1.player.source, PlayerIdentitySource::LiveClientApi);
        assert_eq!(s1.player.riot_id, "tducn#2111");
        assert_eq!(s1.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s1.player.in_active_game, Some(true));
        assert_eq!(s1.lobby_players.len(), 1);
        assert_eq!(s1.lobby_players[0].source, "live_api");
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
