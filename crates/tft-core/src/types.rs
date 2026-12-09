use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_LEVEL: u8 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataSourceMode {
    Live,
    Mock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerIdentitySource {
    LiveClientApi,
    LcuLockfile,
    RiotApi,
    PinnedDefault,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerIdentity {
    pub riot_id: String,
    pub game_name: String,
    pub tag_line: String,
    pub region: String,
    pub source: PlayerIdentitySource,
    pub puuid: Option<String>,
    pub tier: Option<String>,
    pub rank: Option<String>,
    pub league_points: Option<u32>,
    pub wins: Option<u32>,
    pub losses: Option<u32>,
    pub in_active_game: Option<bool>,
    pub active_game_id: Option<u64>,
    pub api_key_configured: bool,
    #[serde(default)]
    pub api_access_mode: String,
    pub status_message: Option<String>,
}

impl PlayerIdentity {
    pub fn pinned_default() -> Self {
        Self {
            riot_id: "tducn#2111".to_string(),
            game_name: "tducn".to_string(),
            tag_line: "2111".to_string(),
            region: "vn2".to_string(),
            source: PlayerIdentitySource::PinnedDefault,
            puuid: None,
            tier: None,
            rank: None,
            league_points: None,
            wins: None,
            losses: None,
            in_active_game: None,
            active_game_id: None,
            api_key_configured: false,
            api_access_mode: "none".to_string(),
            status_message: None,
        }
    }
}

impl Default for PlayerIdentity {
    fn default() -> Self {
        Self::pinned_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LobbyPlayer {
    pub riot_id: String,
    pub is_self: bool,
    pub is_dead: bool,
    #[serde(default)]
    pub hp: Option<u8>,
    pub level: Option<u8>,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RoundInfo {
    pub stage: u8,
    pub round: u8,
}

impl RoundInfo {
    pub fn is_valid(&self) -> bool {
        (1..=9).contains(&self.stage) && (1..=8).contains(&self.round)
    }

    pub fn label(&self) -> String {
        if !self.is_valid() {
            "--".to_string()
        } else {
            format!("{}-{}", self.stage, self.round)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopSlotState {
    pub slot: usize,
    pub raw_text: String,
    pub matched_champion: Option<String>,
    pub matched_api_name: Option<String>,
    #[serde(default)]
    pub icon_url: String,
    pub cost: Option<u8>,
    pub should_buy: bool,
    pub highlight_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentChoiceState {
    pub slot: usize,
    pub raw_text: String,
    pub matched_augment: Option<String>,
    #[serde(default)]
    pub icon_url: String,
    pub tier: Option<String>,
    pub rarity: String,
    pub description: String,
    pub recommended: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HexIdentitySource {
    CursorInspect,
    ShopBuyTrack,
    DragMoveTrack,
    TraitSolver,
    VisualClassifier,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotIdentity {
    pub api_name: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    pub cost: u8,
    pub source: HexIdentitySource,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OccupiedSlot {
    pub index: u8,
    pub stars: u8,
    #[serde(default)]
    pub unit: Option<SlotIdentity>,
}

impl OccupiedSlot {
    pub fn cv(index: u8, stars: u8) -> Self {
        Self {
            index,
            stars,
            unit: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HexMatchStatus {
    Exact,
    WrongUnit,
    OccupiedUnverified,
    #[default]
    Empty,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedTrait {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    pub count: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectedUnit {
    pub api_name: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    pub cost: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetHexMarker {
    pub board_index: u8,
    pub api_name: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    pub cost: u8,
    pub is_carry: bool,
    pub occupied: bool,
    #[serde(default)]
    pub match_status: HexMatchStatus,
    #[serde(default)]
    pub detected_unit_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardPositioningAdvice {
    pub matched_count: usize,
    pub target_count: usize,
    pub misplaced_indices: Vec<u8>,
    pub markers: Vec<TargetHexMarker>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub is_component: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardState {
    #[serde(default)]
    pub occupied_hexes: Vec<OccupiedSlot>,
    #[serde(default)]
    pub bench_slots: Vec<OccupiedSlot>,
    #[serde(default)]
    pub observed_traits: Vec<ObservedTrait>,
    #[serde(default)]
    pub inspected_unit: Option<InspectedUnit>,
    #[serde(default)]
    pub known_units: Vec<InspectedUnit>,
    #[serde(default)]
    pub item_bench_count: usize,
    #[serde(default)]
    pub observed_items: Vec<ObservedItem>,
    #[serde(default)]
    pub positioning: Option<BoardPositioningAdvice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveGameState {
    pub source: DataSourceMode,
    pub connected: bool,
    pub live_api_connected: bool,
    pub ocr_active: bool,
    pub window_attached: bool,
    pub window_size: Option<(u32, u32)>,
    pub game_time_secs: f64,
    pub round: RoundInfo,
    pub gold: Option<u8>,
    pub hp: Option<u8>,
    pub level: Option<u8>,
    pub shop: Vec<ShopSlotState>,
    #[serde(default)]
    pub augments: Vec<AugmentChoiceState>,
    #[serde(default)]
    pub board: BoardState,
    pub ocr_latency_ms: u64,
    #[serde(default)]
    pub player: PlayerIdentity,
    #[serde(default)]
    pub lobby_players: Vec<LobbyPlayer>,
}

impl LiveGameState {
    pub fn disconnected() -> Self {
        Self {
            source: DataSourceMode::Live,
            connected: false, live_api_connected: false, ocr_active: false,
            window_attached: false, window_size: None, game_time_secs: 0.0,
            round: RoundInfo::default(), gold: None, hp: None, level: None,
            shop: (0..5).map(|slot| ShopSlotState {
                slot, raw_text: String::new(), matched_champion: None,
                matched_api_name: None, icon_url: String::new(), cost: None, should_buy: false, highlight_reason: None,
            }).collect(),
            augments: Vec::new(), board: BoardState::default(), ocr_latency_ms: 0,
            player: PlayerIdentity::pinned_default(),
            lobby_players: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EconomyAction {
    Save,
    LevelUp,
    Roll,
    Stabilize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomyAdvice {
    pub action: EconomyAction,
    pub action_label: String,
    pub reason: String,
    pub tempo_note: String,
    pub next_interest_threshold: u8,
    pub gold_to_interest: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollOdds {
    pub level: u8,
    pub odds: [u8; 5],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompSuggestion {
    pub slug: String,
    pub title: String,
    pub tier: String,
    pub style: String,
    pub score: f32,
    pub matched_units: Vec<String>,
    #[serde(default)]
    pub matched_owned_units: Vec<String>,
    #[serde(default)]
    pub matched_shop_units: Vec<String>,
    #[serde(default)]
    pub matched_traits: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudCalibration {
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub stage: NormalizedRect,
    pub gold: NormalizedRect,
    pub level: NormalizedRect,
    pub shop_slots: [NormalizedRect; 5],
    #[serde(default = "default_augment_slots")]
    pub augment_slots: [NormalizedRect; 3],
    #[serde(default = "default_board_hexes")]
    pub board_hexes: [NormalizedRect; 28],
    #[serde(default = "default_bench_slots")]
    pub bench_slots: [NormalizedRect; 9],
    #[serde(default = "default_trait_panel")]
    pub trait_panel: NormalizedRect,
    #[serde(default = "default_inspect_panel")]
    pub inspect_panel: NormalizedRect,
    #[serde(default = "default_item_bench_slots")]
    pub item_bench_slots: [NormalizedRect; 10],
}

pub fn default_augment_slots() -> [NormalizedRect; 3] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    [
        NormalizedRect::new(417.0 / W, 524.0 / H, 270.0 / W, 56.0 / H),
        NormalizedRect::new(825.0 / W, 524.0 / H, 270.0 / W, 56.0 / H),
        NormalizedRect::new(1230.0 / W, 524.0 / H, 270.0 / W, 56.0 / H),
    ]
}

pub fn default_board_hexes() -> [NormalizedRect; 28] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    let mut out = [NormalizedRect::new(0.0, 0.0, 0.04, 0.05); 28];
    let mut row = 0usize;
    while row < 4 {
        let mut col = 0usize;
        while col < 7 {
            let stagger = if row % 2 == 1 { 58.0 } else { 0.0 };
            let x = (532.0 + col as f32 * 116.0 + stagger) / W;
            let y = (342.0 + row as f32 * 78.0) / H;
            out[row * 7 + col] = NormalizedRect::new(x, y, 86.0 / W, 58.0 / H);
            col += 1;
        }
        row += 1;
    }
    out
}

pub fn default_bench_slots() -> [NormalizedRect; 9] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    let mut out = [NormalizedRect::new(0.0, 0.0, 0.05, 0.05); 9];
    let mut i = 0usize;
    while i < 9 {
        out[i] = NormalizedRect::new((356.0 + i as f32 * 122.0) / W, 672.0 / H, 98.0 / W, 62.0 / H);
        i += 1;
    }
    out
}

pub fn default_trait_panel() -> NormalizedRect {
    NormalizedRect::new(18.0 / 1920.0, 220.0 / 1080.0, 184.0 / 1920.0, 440.0 / 1080.0)
}

pub fn default_inspect_panel() -> NormalizedRect {
    NormalizedRect::new(1680.0 / 1920.0, 188.0 / 1080.0, 224.0 / 1920.0, 596.0 / 1080.0)
}

// shortcut: 1080p item bench slots estimated for standard 16:9 TFT left shelf, calibrate on real VN screenshots in Milestone 4
pub fn default_item_bench_slots() -> [NormalizedRect; 10] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    let mut out = [NormalizedRect::new(0.0, 0.0, 0.02, 0.02); 10];
    let mut i = 0usize;
    while i < 10 {
        let x = (314.0 - i as f32 * 5.5) / W;
        let y = (548.0 + i as f32 * 26.0) / H;
        out[i] = NormalizedRect::new(x, y, 36.0 / W, 24.0 / H);
        i += 1;
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompUnitItem {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompUnit {
    pub api_name: String,
    pub name: String,
    pub cost: u8,
    pub stars: u8,
    pub board_index: Option<i32>,
    pub items: Vec<CompUnitItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompTip {
    pub stage: String,
    pub tip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompStats {
    pub avg_place: f32,
    pub top4_rate: f32,
    pub win_rate: f32,
    pub sample_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaComp {
    pub slug: String,
    pub title: String,
    pub tier: String,
    pub style: String,
    pub difficulty: String,
    #[serde(default)]
    pub team_planner_code: String,
    #[serde(default)]
    pub stats: Option<CompStats>,
    pub core_units: Vec<CompUnit>,
    pub early_units: Vec<CompUnit>,
    pub augments: Vec<String>,
    pub tips: Vec<CompTip>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionInfo {
    pub id: String,
    pub name: String,
    pub cost: u8,
    #[serde(default)]
    pub icon_url: String,
    pub traits: Vec<String>,
    #[serde(default)]
    pub team_code: String,
    #[serde(default)]
    pub planner_order: Option<usize>,
    #[serde(default)]
    pub unlock_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    pub is_component: bool,
    pub recipe: Vec<String>,
    pub recipe_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraitInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub breakpoints: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub rarity: String,
    #[serde(default)]
    pub stage_tiers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TftDataset {
    #[serde(default)]
    pub schema_version: u8,
    pub patch: String,
    pub set_number: u8,
    pub locale: String,
    pub champions: Vec<ChampionInfo>,
    pub items: Vec<ItemInfo>,
    pub traits: Vec<TraitInfo>,
    #[serde(default)]
    pub augments: Vec<AugmentInfo>,
    pub comps: Vec<MetaComp>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlaySnapshot {
    pub state: LiveGameState,
    pub economy: EconomyAdvice,
    pub roll_odds: Option<RollOdds>,
    pub pinned_comp: Option<MetaComp>,
    #[serde(default)]
    pub suggested_comps: Vec<CompSuggestion>,
    pub calibration: HudCalibration,
    pub click_through: bool,
    pub debug_boxes: bool,
    #[serde(default)]
    pub board_guide: bool,
}
