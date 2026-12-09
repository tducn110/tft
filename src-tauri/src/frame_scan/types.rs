use super::*;

/// Everything one frame's capture + recognition produces; `poll_once_state` fuses it afterwards.
pub(crate) struct FrameScan {
    pub(crate) ocr_round: Option<RoundInfo>,
    pub(crate) ocr_gold: Option<u8>,
    pub(crate) ocr_level: Option<u8>,
    pub(crate) ocr_xp: Option<(u8, u8)>,
    pub(crate) round_timer_secs: Option<u8>,
    pub(crate) raw_stage_text: String,
    pub(crate) raw_gold_text: String,
    pub(crate) raw_level_text: String,
    pub(crate) raw_xp_text: String,
    pub(crate) raw_trait_text: String,
    pub(crate) raw_inspect_text: String,
    pub(crate) raw_unit_inspect_text: String,
    pub(crate) ocr_latency_ms: u64,
    pub(crate) ocr_cache_hits: usize,
    pub(crate) ocr_cache_misses: usize,
    pub(crate) ocr_active: bool,
    pub(crate) augments: Vec<AugmentChoiceState>,
    pub(crate) shop_slots: Vec<ShopSlotState>,
    pub(crate) cv_hexes: Vec<OccupiedSlot>,
    pub(crate) cv_bench: Vec<OccupiedSlot>,
    pub(crate) item_bench_slots: Vec<u8>,
    pub(crate) board_scan_status: BoardScanStatus,
    pub(crate) board_owner: BoardOwner,
    pub(crate) sidebar_players: Vec<(String, Option<u8>)>,
    pub(crate) cursor: CursorSlotContext,
    pub(crate) scene: SceneKind,
    pub(crate) calibration_status: Option<CalibrationStatus>,
    pub(crate) frame_usable: bool,
    pub(crate) capture_ms: u64,
    pub(crate) calibration_ms: u64,
    pub(crate) cv_ms: u64,
    pub(crate) ocr_ms: u64,
}

impl Default for FrameScan {
    fn default() -> Self {
        Self {
            ocr_round: None,
            ocr_gold: None,
            ocr_level: None,
            ocr_xp: None,
            round_timer_secs: None,
            raw_stage_text: String::new(),
            raw_gold_text: String::new(),
            raw_level_text: String::new(),
            raw_xp_text: String::new(),
            raw_trait_text: String::new(),
            raw_inspect_text: String::new(),
            raw_unit_inspect_text: String::new(),
            ocr_latency_ms: 0,
            ocr_cache_hits: 0,
            ocr_cache_misses: 0,
            ocr_active: false,
            augments: Vec::new(),
            shop_slots: (0..5)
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
                .collect(),
            cv_hexes: Vec::new(),
            cv_bench: Vec::new(),
            item_bench_slots: Vec::new(),
            board_scan_status: BoardScanStatus::Unknown,
            board_owner: BoardOwner::Unknown,
            sidebar_players: Vec::new(),
            cursor: Default::default(),
            scene: SceneKind::Unknown,
            calibration_status: None,
            frame_usable: false,
            capture_ms: 0,
            calibration_ms: 0,
            cv_ms: 0,
            ocr_ms: 0,
        }
    }
}

/// Grabs the client area of a window into the reusable buffer; the real one is `win_overlay::capture_client_rect_reused`.
pub(crate) type CaptureFn<'a> = &'a dyn Fn(
    &mut win_overlay::CaptureBuffer,
    win_overlay::TftWindowRect,
    bool,
) -> anyhow::Result<image::RgbaImage>;

/// Values `scan_window`/`scan_frame` read from the poll tick that owns them.
pub(crate) struct ScanInputs<'a> {
    pub(crate) capture: CaptureFn<'a>,
    pub(crate) now_ms: u64,
    pub(crate) total_started: Instant,
    pub(crate) live_api_ms: u64,
    pub(crate) cal: &'a HudCalibration,
    pub(crate) live_snap: &'a Option<tft_core::LiveApiSnapshot>,
    pub(crate) session_snap: &'a MatchSession,
    pub(crate) configured_riot_id: &'a String,
    pub(crate) active_game_id: Option<u64>,
    pub(crate) capture_excluded: bool,
    pub(crate) live_gold: Option<u8>,
    pub(crate) live_level: Option<u8>,
    pub(crate) live_hp: Option<u8>,
    pub(crate) live_round: Option<RoundInfo>,
}

pub(crate) enum ScanFlow {
    Continue,
    Early(LiveGameState),
}
