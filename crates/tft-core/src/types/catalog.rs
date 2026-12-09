use super::*;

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
