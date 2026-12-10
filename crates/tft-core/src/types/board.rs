use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HexIdentitySource {
    CursorInspect,
    ShopBuyTrack,
    DragMoveTrack,
    TraitSolver,
    VisualClassifier,
    GameEvents,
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
    #[serde(default)]
    pub visual_hash: Option<u64>,
}

impl OccupiedSlot {
    pub fn cv(index: u8, stars: u8) -> Self {
        Self {
            index,
            stars,
            unit: None,
            visual_hash: None,
        }
    }

    pub fn cv_with_hash(index: u8, stars: u8, visual_hash: u64) -> Self {
        Self {
            index,
            stars,
            unit: None,
            visual_hash: Some(visual_hash),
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

fn default_item_count() -> u8 {
    1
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
    #[serde(default = "default_item_count")]
    pub count: u8,
    #[serde(default)]
    pub slots: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionCopySummary {
    pub api_name: String,
    pub name: String,
    #[serde(default)]
    pub icon_url: String,
    pub cost: u8,
    pub copies: u8,
    pub board_count: u8,
    pub bench_count: u8,
    pub to_next_star: u8,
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
    pub champion_copies: Vec<ChampionCopySummary>,
    #[serde(default)]
    pub item_bench_count: usize,
    #[serde(default)]
    pub item_bench_occupied_slots: Vec<u8>,
    #[serde(default)]
    pub observed_items: Vec<ObservedItem>,
    #[serde(default)]
    pub positioning: Option<BoardPositioningAdvice>,
    #[serde(default)]
    pub scan_status: BoardScanStatus,
    #[serde(default)]
    pub owner: BoardOwner,
}
