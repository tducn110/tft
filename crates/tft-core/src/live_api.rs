use crate::types::{LobbyPlayer, MAX_LEVEL, RoundInfo};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const LIVE_API_URLS: [&str; 2] = [
    "https://127.0.0.1:2999/liveclientdata/allgamedata",
    "http://127.0.0.1:2999/liveclientdata/allgamedata",
];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LiveApiSnapshot {
    pub game_time_secs: f64,
    pub estimated_round: RoundInfo,
    pub gold: Option<u8>,
    pub level: Option<u8>,
    pub hp: Option<u8>,
    pub active_player_name: String,
    pub alive_players: usize,
    #[serde(default)]
    pub lobby_players: Vec<LobbyPlayer>,
}

#[derive(Debug, Clone)]
pub enum LiveApiPoll {
    Unavailable,
    OtherGame,
    Snapshot(LiveApiSnapshot),
}

fn other_game(raw: &Value) -> bool {
    raw.pointer("/gameData/gameMode")
        .and_then(Value::as_str)
        .is_some_and(|mode| !mode.trim().is_empty() && !mode.trim().eq_ignore_ascii_case("TFT"))
}

/// Polls Riot Games' local Live Client Data API (`127.0.0.1:2999`).
/// Uses HTTPS with self-signed TLS acceptance and falls back to HTTP for local test harnesses.
pub struct RiotLiveApiClient {
    client: reqwest::blocking::Client,
}

impl RiotLiveApiClient {
    pub fn new() -> anyhow::Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_millis(450))
            .connect_timeout(std::time::Duration::from_millis(45))
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .danger_accept_invalid_certs(true)
            .build()?;
        Ok(Self { client })
    }

    pub fn poll(&self) -> LiveApiPoll {
        for (idx, url) in LIVE_API_URLS.iter().enumerate() {
            match self.client.get(*url).send() {
                Ok(resp) => {
                    if let Ok(ok_resp) = resp.error_for_status() {
                        if let Ok(json) = ok_resp.json::<Value>() {
                            if other_game(&json) {
                                return LiveApiPoll::OtherGame;
                            }
                            if let Ok(snapshot) = parse_allgamedata_json(&json) {
                                return LiveApiPoll::Snapshot(snapshot);
                            }
                        }
                    }
                }
                Err(err) => {
                    // When port 2999 is closed (no match running), skip redundant HTTP fallback.
                    if idx == 0 && (err.is_connect() || err.is_timeout()) {
                        return LiveApiPoll::Unavailable;
                    }
                }
            }
        }
        LiveApiPoll::Unavailable
    }
}

/// Convert match seconds into an approximate TFT `(stage, round)` pair.
/// Adapted from `Mattbusel/tft-synapse` (`tft-capture/src/live_api.rs`).
pub fn game_time_to_stage_round(secs: f64) -> RoundInfo {
    if !secs.is_finite() || secs < 0.0 {
        return RoundInfo::default();
    }
    const SCHEDULE: &[(f64, u8, u8)] = &[
        (0.0, 1, 1),
        (30.0, 1, 2),
        (65.0, 1, 3),
        (100.0, 1, 4),
        (140.0, 2, 1),
        (175.0, 2, 2),
        (220.0, 2, 3),
        (265.0, 2, 4),
        (310.0, 2, 5),
        (355.0, 2, 6),
        (400.0, 2, 7),
        (445.0, 3, 1),
        (480.0, 3, 2),
        (530.0, 3, 3),
        (580.0, 3, 4),
        (630.0, 3, 5),
        (680.0, 3, 6),
        (730.0, 3, 7),
        (780.0, 4, 1),
        (815.0, 4, 2),
        (870.0, 4, 3),
        (925.0, 4, 4),
        (980.0, 4, 5),
        (1035.0, 4, 6),
        (1090.0, 4, 7),
        (1145.0, 5, 1),
        (1180.0, 5, 2),
        (1240.0, 5, 3),
        (1300.0, 5, 4),
        (1360.0, 5, 5),
        (1420.0, 6, 1),
        (1455.0, 6, 2),
        (1520.0, 6, 3),
        (1585.0, 6, 4),
        (1650.0, 6, 5),
        (1715.0, 7, 1),
    ];

    let mut round = RoundInfo { stage: 1, round: 1 };
    for &(t, s, r) in SCHEDULE {
        if secs >= t {
            round = RoundInfo { stage: s, round: r };
        } else {
            break;
        }
    }
    round
}

fn non_empty_str(obj: &Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn extract_player_name(obj: &Map<String, Value>) -> String {
    if let Some(riot_id) = non_empty_str(obj, "riotId") {
        return riot_id;
    }
    if let (Some(game), Some(tag)) = (
        non_empty_str(obj, "riotIdGameName"),
        non_empty_str(obj, "riotIdTagLine"),
    ) {
        return format!("{game}#{tag}");
    }
    non_empty_str(obj, "summonerName")
        .or_else(|| non_empty_str(obj, "riotIdGameName"))
        .unwrap_or_default()
}

/// Parse Riot Live Client Data `/liveclientdata/allgamedata` JSON payload.
pub fn parse_allgamedata_json(raw: &Value) -> anyhow::Result<LiveApiSnapshot> {
    let active = raw
        .get("activePlayer")
        .and_then(Value::as_object)
        .ok_or_else(|| anyhow::anyhow!("missing activePlayer object"))?;

    anyhow::ensure!(!other_game(raw), "Live API is not reporting a TFT match");

    let gold = active
        .get("currentGold")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite() && (0.0..=255.0).contains(v))
        .map(|v| v as u8);

    let level = active
        .get("level")
        .and_then(|v| v.as_u64())
        .filter(|v| (1..=u64::from(MAX_LEVEL)).contains(v))
        .map(|v| v as u8);

    let hp = active
        .get("championStats")
        .and_then(|s| s.get("currentHealth"))
        .and_then(|v| v.as_f64())
        .or_else(|| active.get("health").and_then(|v| v.as_f64()))
        .filter(|h| h.is_finite() && (0.0..=100.0).contains(h))
        .map(|h| h.round() as u8);

    anyhow::ensure!(
        gold.is_some() || level.is_some() || hp.is_some(),
        "Live API contains no usable player data"
    );

    let active_player_name = extract_player_name(active);

    let game_time_secs = raw
        .get("gameData")
        .and_then(|g| g.get("gameTime"))
        .and_then(|t| t.as_f64())
        .filter(|t| t.is_finite() && *t >= 0.0)
        .ok_or_else(|| anyhow::anyhow!("missing or invalid gameTime"))?;

    let mut alive_players = 0usize;
    let mut lobby_players = Vec::new();
    if let Some(arr) = raw.get("allPlayers").and_then(Value::as_array) {
        for entry in arr {
            let Some(obj) = entry.as_object() else {
                continue;
            };
            let is_dead = obj.get("isDead").and_then(Value::as_bool).unwrap_or(false);
            if !is_dead {
                alive_players += 1;
            }
            let riot_id = extract_player_name(obj);
            if riot_id.is_empty() {
                continue;
            }
            let player_level = obj
                .get("level")
                .and_then(Value::as_u64)
                .filter(|v| (1..=u64::from(MAX_LEVEL)).contains(v))
                .map(|v| v as u8);
            let is_self =
                !active_player_name.is_empty() && riot_id.eq_ignore_ascii_case(&active_player_name);
            lobby_players.push(LobbyPlayer {
                riot_id,
                is_self,
                is_dead,
                hp: None,
                level: player_level,
                source: "live_api".to_string(),
            });
        }
    }

    Ok(LiveApiSnapshot {
        game_time_secs,
        estimated_round: game_time_to_stage_round(game_time_secs),
        gold,
        level,
        hp,
        active_player_name,
        alive_players,
        lobby_players,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_other_games_from_an_unavailable_or_unknown_mode() {
        assert!(other_game(
            &serde_json::json!({"gameData": {"gameMode": "CLASSIC"}})
        ));
        assert!(!other_game(
            &serde_json::json!({"gameData": {"gameMode": "TFT"}})
        ));
        assert!(!other_game(&serde_json::json!({})));
        assert!(!other_game(
            &serde_json::json!({"gameData": {"gameMode": ""}})
        ));
    }

    #[test]
    fn stage_round_schedule_tracks_key_tempos() {
        assert_eq!(
            game_time_to_stage_round(10.0),
            RoundInfo { stage: 1, round: 1 }
        );
        assert_eq!(
            game_time_to_stage_round(180.0),
            RoundInfo { stage: 2, round: 2 }
        );
        assert_eq!(
            game_time_to_stage_round(485.0),
            RoundInfo { stage: 3, round: 2 }
        );
        assert_eq!(
            game_time_to_stage_round(820.0),
            RoundInfo { stage: 4, round: 2 }
        );
    }

    #[test]
    fn parse_riot_live_client_payload() {
        let sample = serde_json::json!({
            "activePlayer": {
                "summonerName": "ProPlayerVN",
                "currentGold": 46.0,
                "level": 6,
                "championStats": { "currentHealth": 78.4 }
            },
            "allPlayers": [
                { "summonerName": "P1", "isDead": false },
                { "summonerName": "P2", "isDead": true },
                { "summonerName": "P3", "isDead": false }
            ],
            "gameData": { "gameTime": 485.0 }
        });

        let snap = parse_allgamedata_json(&sample).expect("parse live api");
        assert_eq!(snap.gold, Some(46));
        assert_eq!(snap.level, Some(6));
        assert_eq!(snap.hp, Some(78));
        assert_eq!(snap.estimated_round, RoundInfo { stage: 3, round: 2 });
        assert_eq!(snap.alive_players, 2);
        assert_eq!(snap.active_player_name, "ProPlayerVN");
        assert_eq!(snap.lobby_players.len(), 3);
    }

    #[test]
    fn parses_riot_id_variants_and_lobby_players() {
        let sample = serde_json::json!({
            "activePlayer": {
                "riotId": "tducn#2111",
                "summonerName": "OldName",
                "currentGold": 32.0,
                "level": 7,
                "championStats": { "currentHealth": 64.0 }
            },
            "allPlayers": [
                { "riotIdGameName": "TDUCN", "riotIdTagLine": "2111", "isDead": false, "level": 7 },
                { "riotId": "RivalOne#VN2", "isDead": false, "level": 8 },
                { "summonerName": "EliminatedGuy", "isDead": true, "level": 5 }
            ],
            "gameData": { "gameTime": 620.0, "gameMode": "TFT" }
        });

        let snap = parse_allgamedata_json(&sample).expect("parse riotId payload");
        assert_eq!(snap.active_player_name, "tducn#2111");
        assert_eq!(snap.alive_players, 2);
        assert_eq!(snap.lobby_players.len(), 3);
        assert_eq!(
            snap.lobby_players[0],
            LobbyPlayer {
                riot_id: "TDUCN#2111".to_string(),
                is_self: true,
                is_dead: false,
                hp: None,
                level: Some(7),
                source: "live_api".to_string(),
            }
        );
        assert!(!snap.lobby_players[1].is_self);
        assert_eq!(snap.lobby_players[1].riot_id, "RivalOne#VN2");
        assert!(snap.lobby_players[2].is_dead);
        assert_eq!(snap.lobby_players[2].riot_id, "EliminatedGuy");

        // Verify riotIdGameName + riotIdTagLine fallback on activePlayer when riotId is absent
        let split_sample = serde_json::json!({
            "activePlayer": {
                "riotIdGameName": "tducn",
                "riotIdTagLine": "2111",
                "level": 5
            },
            "gameData": { "gameTime": 200.0 }
        });
        let split_snap = parse_allgamedata_json(&split_sample).expect("parse split riotId");
        assert_eq!(split_snap.active_player_name, "tducn#2111");
    }
}
