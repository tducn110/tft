use crate::observation::{
    BoardOwner, BoardScanStatus, CoreObservations, FramePerformance, MatchPhase, SceneKind,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod advice;
mod board;
mod catalog;
mod hud;
mod live;
mod player;

pub use advice::{CompSuggestion, EconomyAction, EconomyAdvice, RollOdds};
pub use board::{
    BoardPositioningAdvice, BoardState, ChampionCopySummary, HexIdentitySource, HexMatchStatus,
    InspectedUnit, ObservedItem, ObservedTrait, OccupiedSlot, SlotIdentity, TargetHexMarker,
};
pub use catalog::{
    AugmentInfo, ChampionInfo, CompStats, CompTip, CompUnit, CompUnitItem, ItemInfo, MetaComp,
    TftDataset, TraitInfo,
};
pub use hud::{
    HudCalibration, NormalizedRect, default_augment_slots, default_bench_slots,
    default_board_hexes, default_inspect_panel, default_item_bench_slots, default_round_timer_rect,
    default_trait_panel, default_unit_inspect_panel, default_xp_rect,
};
pub use live::{
    AugmentChoiceState, DataSourceMode, LiveGameState, OverlaySnapshot, RoundInfo, ShopSlotState,
};
pub use player::{LobbyPlayer, PlayerIdentity, PlayerIdentitySource};

pub const MAX_LEVEL: u8 = 11;
