pub mod advisor;
pub mod board;
pub mod calibration;
pub mod coords;
pub mod data;
pub mod diagnostics;
pub mod gep;
pub mod live_api;
pub mod mock_reader;
pub mod observation;
pub mod ocr;
pub mod persistence;
pub mod riot_api;
pub mod tuning;
pub mod types;

pub use advisor::{
    advise_economy, annotate_augments, annotate_shop, annotate_shop_with_copies,
    roll_odds_for_level, suggest_comps,
};
pub use board::{
    BoardCvScan, BoardIdentityContext, CursorSlotContext, HexVisualClassifier, build_board_state,
    build_board_state_with_identity, classify_scene, compute_champion_copies,
    compute_slot_visual_hash, detect_augment_modal_cv, detect_augment_modal_cv_resolved,
    detect_enemy_hp_bar, detect_item_slot_occupied, detect_slot_unit, evaluate_board_positioning,
    parse_inspected_unit, parse_lobby_sidebar_text, parse_observed_items, parse_trait_panel_text,
    reconcile_slot_identities, resolve_cursor_slot, resolve_cursor_slot_in_layout,
    scan_board_and_bench_cv, scan_board_and_bench_detailed, scan_item_bench_cv,
    scan_item_bench_slots_cv, visual_hash_distance,
};
pub use calibration::{
    AnchorTemplate, CalibrationGroup, CalibrationStatus, GroupCalibration, ResolvedLayout,
    VisualCalibrator, is_usable_game_frame, load_anchor_templates, match_template_ncc,
    save_anchor_templates,
};
pub use coords::{HudAnchor, crop_region, crop_region_anchored};
pub use data::{TftCatalog, normalize_vi_text, sync_latest_dataset};
pub use diagnostics::{RecognitionReport, ValidationReport, write_diagnostic_bundle};
pub use gep::{
    GEP_INGEST_PORT, GEP_SNAPSHOT_MAX_AGE_MS, GEP_TFT_GAME_ID, GepItemOwner, GepItemStack,
    GepRosterPlayer, GepSnapshot, GepUnit, GepVitals,
};
pub use live_api::{
    LiveApiPoll, LiveApiSnapshot, RiotLiveApiClient, game_time_to_stage_round,
    parse_allgamedata_json,
};
pub use mock_reader::MockReader;
pub use observation::{
    BoardOwner, BoardScanStatus, CoreObservations, FramePerformance, MatchPhase, Observation,
    ObservationSource, ObservationStatus, SceneKind,
};
pub use ocr::{
    GpuAdapterInfo, HudOcrResult, OcrAccelerator, OcrScanRequest, OcrVramProfile, TftOcrEngine,
    build_augment_slots, build_shop_slots, parse_stage_text, parse_timer_text, parse_uint_text,
    parse_xp_text, plan_vram_profile,
};
pub use persistence::save_json_atomic;
pub use riot_api::{
    DEFAULT_PLATFORM, DEFAULT_RIOT_ID, DEFAULT_RIOT_PROXY_URL, LcuDetectedPlayer, LcuLockfile,
    MatchHistoryPayload, MatchParticipantRecord, MatchRecord, MatchTraitRecord, MatchUnitRecord,
    RiotApiClient, RiotApiSyncResult, detect_lcu_player, match_regional_host_for_platform,
    normalize_platform, parse_match_v1_json, parse_riot_id, regional_host_for_platform,
    resolve_riot_proxy_url,
};
pub use tuning::Tuning;
pub use types::*;
