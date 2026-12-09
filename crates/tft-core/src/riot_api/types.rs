use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LcuLockfile {
    pub name: String,
    pub pid: u32,
    pub port: u16,
    pub password: String,
    pub protocol: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuDetectedPlayer {
    pub riot_id: String,
    pub game_name: String,
    pub tag_line: String,
    pub puuid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TftLeagueEntry {
    pub queue_type: String,
    pub tier: String,
    pub rank: String,
    pub league_points: u32,
    pub wins: u32,
    pub losses: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiotApiSyncResult {
    pub identity: PlayerIdentity,
    pub lobby_players: Vec<LobbyPlayer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchUnitRecord {
    pub character_id: String,
    pub tier: u8,
    pub rarity: u8,
    #[serde(default)]
    pub item_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchTraitRecord {
    pub name: String,
    pub num_units: u8,
    pub style: u8,
    pub tier_current: u8,
    pub tier_total: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchParticipantRecord {
    pub puuid: String,
    pub riot_id: String,
    pub placement: u8,
    pub level: u8,
    pub gold_left: u32,
    pub last_round: u8,
    pub time_eliminated: f64,
    pub total_damage_to_players: u32,
    pub players_eliminated: u32,
    pub win: bool,
    #[serde(default)]
    pub augments: Vec<String>,
    #[serde(default)]
    pub traits: Vec<MatchTraitRecord>,
    #[serde(default)]
    pub units: Vec<MatchUnitRecord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchRecord {
    pub match_id: String,
    pub game_datetime: u64,
    pub game_length_secs: f64,
    pub queue_id: u32,
    pub tft_set_number: u32,
    pub tft_game_type: String,
    #[serde(default)]
    pub participants: Vec<MatchParticipantRecord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchHistoryPayload {
    pub riot_id: String,
    pub region: String,
    pub puuid: Option<String>,
    #[serde(default)]
    pub matches: Vec<MatchRecord>,
    pub last_synced_ms: Option<u64>,
    pub status_message: Option<String>,
}

impl MatchHistoryPayload {
    pub fn empty(riot_id: impl Into<String>, region: impl Into<String>) -> Self {
        Self {
            riot_id: riot_id.into(),
            region: region.into(),
            puuid: None,
            matches: Vec::new(),
            last_synced_ms: None,
            status_message: None,
        }
    }
}
