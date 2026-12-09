use super::*;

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
