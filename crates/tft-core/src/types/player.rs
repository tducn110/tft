use super::*;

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
