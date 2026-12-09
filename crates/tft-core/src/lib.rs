pub mod advisor;
pub mod board;
pub mod coords;
pub mod data;
pub mod live_api;
pub mod mock_reader;
pub mod ocr;
pub mod persistence;
pub mod riot_api;
pub mod types;

pub use advisor::{
    advise_economy, annotate_augments, annotate_shop, roll_odds_for_level, suggest_comps,
};
pub use board::{
    BoardIdentityContext, CursorSlotContext, HexVisualClassifier, build_board_state,
    build_board_state_with_identity, detect_augment_modal_cv, detect_item_slot_occupied,
    detect_slot_unit, evaluate_board_positioning, parse_inspected_unit, parse_lobby_sidebar_text,
    parse_observed_items, parse_trait_panel_text, reconcile_slot_identities, resolve_cursor_slot,
    scan_board_and_bench_cv, scan_item_bench_cv,
};
pub use coords::{HudAnchor, crop_region, crop_region_anchored};
pub use data::{TftCatalog, normalize_vi_text, sync_latest_dataset};
pub use live_api::{
    LiveApiPoll, LiveApiSnapshot, RiotLiveApiClient, game_time_to_stage_round, parse_allgamedata_json,
};
pub use mock_reader::MockReader;
pub use persistence::save_json_atomic;
pub use riot_api::{
    DEFAULT_PLATFORM, DEFAULT_RIOT_ID, DEFAULT_RIOT_PROXY_URL, LcuDetectedPlayer, LcuLockfile,
    MatchHistoryPayload, MatchParticipantRecord, MatchRecord, MatchTraitRecord, MatchUnitRecord,
    RiotApiClient, RiotApiSyncResult, detect_lcu_player, match_regional_host_for_platform,
    normalize_platform, parse_match_v1_json, parse_riot_id, regional_host_for_platform,
    resolve_riot_proxy_url,
};
pub use ocr::{
    GpuAdapterInfo, HudOcrResult, OcrAccelerator, OcrVramProfile, TftOcrEngine,
    build_augment_slots, build_shop_slots, parse_stage_text, parse_uint_text, plan_vram_profile,
};
pub use types::*;
