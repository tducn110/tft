use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_LEVEL: u8 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataSourceMode {
    Live,
    Mock,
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
    pub tier: Option<String>,
    pub rarity: String,
    pub description: String,
    pub recommended: bool,
    pub reason: Option<String>,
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
    pub ocr_latency_ms: u64,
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
                matched_api_name: None, cost: None, should_buy: false, highlight_reason: None,
            }).collect(),
            augments: Vec::new(), ocr_latency_ms: 0,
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
}

pub fn default_augment_slots() -> [NormalizedRect; 3] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    [
        NormalizedRect::new(417.0 / W, 550.0 / H, 270.0 / W, 36.0 / H),
        NormalizedRect::new(825.0 / W, 550.0 / H, 270.0 / W, 36.0 / H),
        NormalizedRect::new(1230.0 / W, 550.0 / H, 270.0 / W, 36.0 / H),
    ]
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
    pub breakpoints: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentInfo {
    pub id: String,
    pub name: String,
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
}
