use crate::types::{LobbyPlayer, PlayerIdentity, PlayerIdentitySource};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DEFAULT_RIOT_ID: &str = "tducn#2111";
pub const DEFAULT_PLATFORM: &str = "vn2";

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

/// Split `"gameName#tagLine"` into trimmed `(game_name, tag_line)`.
/// Rejects inputs missing `#`, containing multiple `#`, or with empty name/tag.
pub fn parse_riot_id(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    let (game, tag) = trimmed.split_once('#')?;
    let game = game.trim();
    let tag = tag.trim();
    if game.is_empty() || tag.is_empty() || tag.contains('#') {
        return None;
    }
    Some((game.to_string(), tag.to_string()))
}

/// Normalize and validate a Riot platform routing code (e.g. `"vn2"`, `"kr"`, `"na1"`).
pub fn normalize_platform(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Ok(DEFAULT_PLATFORM.to_string());
    }
    anyhow::ensure!(
        trimmed.len() <= 8 && trimmed.bytes().all(|b| b.is_ascii_alphanumeric()),
        "Mã máy chủ Riot không hợp lệ (ví dụ: vn2, sg2, kr, na1, euw1)"
    );
    Ok(trimmed)
}

/// Map Riot platform code to Account-v1 regional routing host.
pub fn regional_host_for_platform(platform: &str) -> &'static str {
    match platform.trim().to_ascii_lowercase().as_str() {
        "na1" | "br1" | "la1" | "la2" => "americas",
        "euw1" | "eun1" | "tr1" | "ru" | "me1" => "europe",
        "vn2" | "sg2" | "tw2" | "th2" | "ph2" | "oc1" | "kr" | "jp1" => "asia",
        _ => "asia",
    }
}

/// Map Riot platform code to `tft-match-v1` regional routing host.
/// Note: SEA platforms (`vn2`, `sg2`, `tw2`, `th2`, `ph2`, `oc1`) route to `sea`,
/// while `kr`/`jp1` route to `asia`.
pub fn match_regional_host_for_platform(platform: &str) -> &'static str {
    match platform.trim().to_ascii_lowercase().as_str() {
        "vn2" | "sg2" | "tw2" | "th2" | "ph2" | "oc1" => "sea",
        "kr" | "jp1" => "asia",
        "na1" | "br1" | "la1" | "la2" => "americas",
        "euw1" | "eun1" | "tr1" | "ru" | "me1" => "europe",
        _ => "sea",
    }
}

/// RFC 3986 path segment percent-encoding using `std` only.
pub fn percent_encode_path_segment(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

/// RFC 4648 standard Base64 encoder using `std` only (for LCU Basic auth).
pub fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Parse League/Riot Client `lockfile` (`name:pid:port:password:protocol`).
pub fn parse_lockfile(contents: &str) -> Option<LcuLockfile> {
    let line = contents.lines().find(|l| !l.trim().is_empty())?.trim();
    let mut parts = line.split(':');
    let name = parts.next()?.trim().to_string();
    let pid: u32 = parts.next()?.trim().parse().ok()?;
    let port: u16 = parts.next()?.trim().parse().ok()?;
    let password = parts.next()?.trim().to_string();
    let protocol = parts.next()?.trim().to_ascii_lowercase();
    if parts.next().is_some()
        || name.is_empty()
        || port == 0
        || password.is_empty()
        || !matches!(protocol.as_str(), "https" | "http")
    {
        return None;
    }
    Some(LcuLockfile {
        name,
        pid,
        port,
        password,
        protocol,
    })
}

/// Parse `/lol-summoner/v1/current-summoner` JSON returned by LCU.
pub fn parse_lcu_current_summoner_json(raw: &Value) -> Option<LcuDetectedPlayer> {
    let obj = raw.as_object()?;
    let puuid = obj
        .get("puuid")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let game_name = obj
        .get("gameName")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let tag_line = obj
        .get("tagLine")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if !game_name.is_empty() && !tag_line.is_empty() {
        return Some(LcuDetectedPlayer {
            riot_id: format!("{game_name}#{tag_line}"),
            game_name: game_name.to_string(),
            tag_line: tag_line.to_string(),
            puuid,
        });
    }

    for key in ["riotId", "displayName", "internalName"] {
        if let Some(raw_name) = obj.get(key).and_then(Value::as_str) {
            if let Some((g, t)) = parse_riot_id(raw_name) {
                return Some(LcuDetectedPlayer {
                    riot_id: format!("{g}#{t}"),
                    game_name: g,
                    tag_line: t,
                    puuid,
                });
            }
        }
    }
    None
}

fn candidate_lockfile_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(custom) = std::env::var("RIOT_LOCKFILE_PATH") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            paths.push(PathBuf::from(trimmed));
        }
    }
    paths.push(PathBuf::from("C:/Riot Games/League of Legends/lockfile"));
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        paths.push(
            PathBuf::from(local_app_data)
                .join("Riot Games")
                .join("Riot Client")
                .join("Config")
                .join("lockfile"),
        );
    }
    paths
}

/// Auto-detect the signed-in Riot/League player via local LCU lockfile.
/// Uses a tight 400ms timeout and self-signed TLS acceptance so it never hangs.
pub fn detect_lcu_player() -> Option<LcuDetectedPlayer> {
    let lockfiles: Vec<LcuLockfile> = candidate_lockfile_paths()
        .into_iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|raw| parse_lockfile(&raw))
        .collect();
    if lockfiles.is_empty() {
        return None;
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(400))
        .connect_timeout(Duration::from_millis(120))
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .danger_accept_invalid_certs(true)
        .build()
        .ok()?;

    for lock in lockfiles {
        let url = format!(
            "{}://127.0.0.1:{}/lol-summoner/v1/current-summoner",
            lock.protocol, lock.port
        );
        let auth = format!("Basic {}", base64_encode(format!("riot:{}", lock.password).as_bytes()));
        let Ok(resp) = client
            .get(&url)
            .header("Authorization", auth)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
        else {
            continue;
        };
        if let Ok(json) = resp.json::<Value>() {
            if let Some(player) = parse_lcu_current_summoner_json(&json) {
                return Some(player);
            }
        }
    }
    None
}

/// Parse Riot `account-v1` `/riot/account/v1/accounts/by-riot-id/...` JSON.
pub fn parse_account_v1_json(raw: &Value) -> anyhow::Result<(String, String, String)> {
    let puuid = raw
        .get("puuid")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Riot Account API không trả về puuid"))?
        .to_string();
    let game_name = raw
        .get("gameName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Riot Account API không trả về gameName"))?
        .to_string();
    let tag_line = raw
        .get("tagLine")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Riot Account API không trả về tagLine"))?
        .to_string();
    Ok((puuid, game_name, tag_line))
}

/// Parse Riot `tft-league-v1` `/tft/league/v1/by-puuid/{puuid}` JSON array.
/// Prefers `queueType == "RANKED_TFT"`, falling back to the first entry with a tier.
pub fn parse_tft_league_v1_json(raw: &Value) -> anyhow::Result<Option<TftLeagueEntry>> {
    let arr = raw
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("Riot TFT League API trả về dữ liệu không phải mảng"))?;

    let parse_entry = |v: &Value| -> Option<TftLeagueEntry> {
        let tier = v.get("tier").and_then(Value::as_str)?.trim();
        if tier.is_empty() {
            return None;
        }
        let queue_type = v
            .get("queueType")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        let rank = v
            .get("rank")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        let league_points = v
            .get("leaguePoints")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        let wins = v
            .get("wins")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        let losses = v
            .get("losses")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        Some(TftLeagueEntry {
            queue_type,
            tier: tier.to_string(),
            rank,
            league_points,
            wins,
            losses,
        })
    };

    let entries: Vec<TftLeagueEntry> = arr.iter().filter_map(parse_entry).collect();
    if let Some(ranked) = entries
        .iter()
        .find(|e| e.queue_type.eq_ignore_ascii_case("RANKED_TFT"))
    {
        return Ok(Some(ranked.clone()));
    }
    Ok(entries.into_iter().next())
}

/// Parse Riot `spectator-tft-v5` `/lol/spectator/tft/v5/active-games/by-puuid/{puuid}` JSON.
pub fn parse_spectator_tft_v5_json(
    raw: &Value,
    self_puuid: &str,
    self_riot_id: &str,
) -> anyhow::Result<(u64, Vec<LobbyPlayer>)> {
    let game_id = raw
        .get("gameId")
        .and_then(Value::as_u64)
        .ok_or_else(|| anyhow::anyhow!("Riot Spectator API thiếu gameId"))?;

    let mut players = Vec::new();
    if let Some(participants) = raw.get("participants").and_then(Value::as_array) {
        for (idx, p) in participants.iter().enumerate() {
            let p_puuid = p
                .get("puuid")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            let is_self = !self_puuid.is_empty() && p_puuid == self_puuid;
            let riot_id = p
                .get("riotId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| is_self.then(|| self_riot_id.to_string()))
                .or_else(|| {
                    p.get("summonerName")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| format!("Người chơi #{}", idx + 1));

            players.push(LobbyPlayer {
                riot_id,
                is_self,
                is_dead: false,
                level: None,
                source: "riot_spectator".to_string(),
            });
        }
    }

    Ok((game_id, players))
}

fn json_u8(v: &Value, key: &str) -> u8 {
    v.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .unwrap_or(0)
}

fn json_u32(v: &Value, key: &str) -> u32 {
    v.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

fn extract_match_participant_riot_id(p: &Value, idx: usize) -> String {
    if let Some(id) = p
        .get("riotId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return id.to_string();
    }
    let game = p
        .get("riotIdGameName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let tag = p
        .get("riotIdTagline")
        .or_else(|| p.get("riotIdTagLine"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (game, tag) {
        (Some(g), Some(t)) => format!("{g}#{t}"),
        (Some(g), None) => g.to_string(),
        _ => p
            .get("summonerName")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Người chơi #{}", idx + 1)),
    }
}

/// Parse Riot `tft-match-v1` `/tft/match/v1/matches/{matchId}` JSON payload.
/// Safely handles `augments` being `null` or omitted (common in Set 19 payloads).
pub fn parse_match_v1_json(match_id: &str, raw: &Value) -> anyhow::Result<MatchRecord> {
    let info = raw
        .get("info")
        .and_then(Value::as_object)
        .ok_or_else(|| anyhow::anyhow!("Riot Match API thiếu trường info"))?;
    let resolved_match_id = raw
        .pointer("/metadata/match_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(match_id)
        .to_string();

    let game_datetime = info
        .get("game_datetime")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let game_length_secs = info
        .get("game_length")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);
    let queue_id = info
        .get("queue_id")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0);
    let tft_set_number = info
        .get("tft_set_number")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0);
    let tft_game_type = info
        .get("tft_game_type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();

    let raw_participants = info
        .get("participants")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("Riot Match API thiếu danh sách participants"))?;

    let mut participants = Vec::with_capacity(raw_participants.len());
    for (idx, p) in raw_participants.iter().enumerate() {
        let puuid = p
            .get("puuid")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        let riot_id = extract_match_participant_riot_id(p, idx);
        let placement = json_u8(p, "placement");
        let level = json_u8(p, "level");
        let gold_left = json_u32(p, "gold_left");
        let last_round = json_u8(p, "last_round");
        let time_eliminated = p
            .get("time_eliminated")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        let total_damage_to_players = json_u32(p, "total_damage_to_players");
        let players_eliminated = json_u32(p, "players_eliminated");
        let win = p
            .get("win")
            .and_then(Value::as_bool)
            .unwrap_or(placement == 1);

        let augments = p
            .get("augments")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let traits = p
            .get("traits")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| {
                        let name = t.get("name").and_then(Value::as_str)?.trim();
                        if name.is_empty() {
                            return None;
                        }
                        Some(MatchTraitRecord {
                            name: name.to_string(),
                            num_units: json_u8(t, "num_units"),
                            style: json_u8(t, "style"),
                            tier_current: json_u8(t, "tier_current"),
                            tier_total: json_u8(t, "tier_total"),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let units = p
            .get("units")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|u| {
                        let character_id = u.get("character_id").and_then(Value::as_str)?.trim();
                        if character_id.is_empty() {
                            return None;
                        }
                        let item_names = u
                            .get("itemNames")
                            .or_else(|| u.get("item_names"))
                            .and_then(Value::as_array)
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                                    .collect()
                            })
                            .unwrap_or_default();
                        Some(MatchUnitRecord {
                            character_id: character_id.to_string(),
                            tier: json_u8(u, "tier"),
                            rarity: json_u8(u, "rarity"),
                            item_names,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        participants.push(MatchParticipantRecord {
            puuid,
            riot_id,
            placement,
            level,
            gold_left,
            last_round,
            time_eliminated,
            total_damage_to_players,
            players_eliminated,
            win,
            augments,
            traits,
            units,
        });
    }

    participants.sort_by_key(|p| if p.placement == 0 { u8::MAX } else { p.placement });

    Ok(MatchRecord {
        match_id: resolved_match_id,
        game_datetime,
        game_length_secs,
        queue_id,
        tft_set_number,
        tft_game_type,
        participants,
    })
}

fn describe_riot_http_error(status: StatusCode, context: &str) -> anyhow::Error {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => anyhow::anyhow!(
            "Riot API Key không hợp lệ hoặc đã hết hạn (HTTP {}). Hãy tạo key mới tại developer.riotgames.com.",
            status.as_u16()
        ),
        StatusCode::NOT_FOUND => anyhow::anyhow!("{context} (HTTP 404)."),
        StatusCode::TOO_MANY_REQUESTS => {
            anyhow::anyhow!("Riot API đang giới hạn tốc độ (HTTP 429). Vui lòng thử lại sau ít giây.")
        }
        other => anyhow::anyhow!("{context} (HTTP {}).", other.as_u16()),
    }
}

/// Official Riot Games REST API client (Account-v1, TFT-League-v1, Spectator-TFT-v5).
pub struct RiotApiClient {
    client: reqwest::blocking::Client,
    proxy_url: Option<String>,
}

impl RiotApiClient {
    pub fn new() -> anyhow::Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(6))
            .connect_timeout(Duration::from_secs(3))
            .user_agent("tft-overlay-vn/0.2")
            .build()?;
        let configured_proxy = std::env::var("TFT_RIOT_PROXY_URL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                option_env!("TFT_RIOT_PROXY_URL")
                    .filter(|value| !value.trim().is_empty())
                    .map(str::to_string)
            });
        let proxy_url = configured_proxy
            .map(|value| {
                let url = reqwest::Url::parse(value.trim())?;
                anyhow::ensure!(
                    url.scheme() == "https" && url.host_str().is_some() && url.username().is_empty() && url.password().is_none(),
                    "TFT_RIOT_PROXY_URL phải là URL HTTPS hợp lệ"
                );
                Ok::<_, anyhow::Error>(url.as_str().trim_end_matches('/').to_string())
            })
            .transpose()?;
        Ok(Self { client, proxy_url })
    }

    fn proxy_json(&self, path: &str, riot_id: &str, platform: &str, extra: &[(&str, String)]) -> anyhow::Result<Value> {
        let base = self.proxy_url.as_deref().ok_or_else(|| anyhow::anyhow!("Riot Proxy chưa cấu hình"))?;
        let mut request = self.client.get(format!("{base}{path}")).query(&[("riotId", riot_id), ("region", platform)]);
        for (key, value) in extra {
            request = request.query(&[(key, value)]);
        }
        let response = request.send().map_err(|e| anyhow::anyhow!("Không thể kết nối Riot Proxy: {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.json::<Value>().unwrap_or(Value::Null);
            let message = body.get("error").and_then(Value::as_str).unwrap_or("Riot Proxy trả về lỗi");
            return Err(match status {
                StatusCode::TOO_MANY_REQUESTS => anyhow::anyhow!("Riot Proxy đang giới hạn lưu lượng (429). Vui lòng thử lại sau ít giây."),
                StatusCode::NOT_FOUND => anyhow::anyhow!("Không tìm thấy Riot ID trên Riot API."),
                _ => anyhow::anyhow!("{message} (Riot Proxy HTTP {})", status.as_u16()),
            });
        }
        response.json().map_err(|e| anyhow::anyhow!("Lỗi đọc dữ liệu Riot Proxy: {e}"))
    }

    fn sync_player_via_proxy(&self, riot_id: &str, platform: &str) -> anyhow::Result<RiotApiSyncResult> {
        let data = self.proxy_json("/v1/player", riot_id, platform, &[])?;
        let account = data.get("account").ok_or_else(|| anyhow::anyhow!("Riot Proxy thiếu dữ liệu account"))?;
        let (puuid, canon_game, canon_tag) = parse_account_v1_json(account)?;
        let canon_riot_id = format!("{canon_game}#{canon_tag}");
        let league = data.get("league").cloned().unwrap_or(Value::Array(Vec::new()));
        let league_entry = parse_tft_league_v1_json(&league)?;
        let spectator_status = data.get("spectatorStatus").and_then(Value::as_u64).unwrap_or(502);
        let mut in_active_game = None;
        let mut active_game_id = None;
        let mut lobby_players = Vec::new();
        let spectator_note = match spectator_status {
            200 => {
                if let Some(spectator) = data.get("spectator") {
                    if let Ok((gid, players)) = parse_spectator_tft_v5_json(spectator, &puuid, &canon_riot_id) {
                        in_active_game = Some(true);
                        active_game_id = Some(gid);
                        lobby_players = players;
                    }
                }
                None
            }
            404 => { in_active_game = Some(false); None }
            403 => Some("API key phía Riot Proxy không có quyền spectator-tft-v5".to_string()),
            429 => Some("Spectator API tạm giới hạn tốc độ (429)".to_string()),
            status => Some(format!("Spectator API HTTP {status}")),
        };
        let status_message = if let Some(note) = spectator_note {
            Some(format!("Đã đồng bộ qua Riot Proxy · {note}"))
        } else if in_active_game == Some(true) {
            Some(format!("Đã đồng bộ qua Riot Proxy · Đang trong trận ({} người chơi)", lobby_players.len()))
        } else if league_entry.is_some() {
            Some("Đã đồng bộ qua Riot Proxy · Hiện không trong trận".to_string())
        } else {
            Some("Đã đồng bộ qua Riot Proxy · Chưa có hạng TFT mùa này".to_string())
        };
        let (tier, rank, league_points, wins, losses) = match league_entry {
            Some(entry) => (Some(entry.tier), (!entry.rank.is_empty()).then_some(entry.rank), Some(entry.league_points), Some(entry.wins), Some(entry.losses)),
            None => (None, None, None, None, None),
        };
        Ok(RiotApiSyncResult {
            identity: PlayerIdentity {
                riot_id: canon_riot_id,
                game_name: canon_game,
                tag_line: canon_tag,
                region: platform.to_string(),
                source: PlayerIdentitySource::RiotApi,
                puuid: Some(puuid), tier, rank, league_points, wins, losses,
                in_active_game, active_game_id, api_key_configured: true, status_message,
            },
            lobby_players,
        })
    }

    fn fetch_match_history_via_proxy(&self, riot_id: &str, platform: &str, cached_matches: &[MatchRecord], count: u8) -> anyhow::Result<MatchHistoryPayload> {
        let cached_by_id: HashMap<&str, &MatchRecord> = cached_matches.iter().map(|m| (m.match_id.as_str(), m)).collect();
        let exclude = cached_by_id.keys().copied().collect::<Vec<_>>().join(",");
        let extra = [("count", count.clamp(1, 10).to_string()), ("exclude", exclude)];
        let data = self.proxy_json("/v1/matches", riot_id, platform, &extra)?;
        let match_ids = data.get("matchIds").and_then(Value::as_array).ok_or_else(|| anyhow::anyhow!("Riot Proxy thiếu danh sách trận"))?;
        let raw_matches = data.get("matches").and_then(Value::as_array).cloned().unwrap_or_default();
        let raw_by_id: HashMap<String, Value> = raw_matches.into_iter().filter_map(|entry| {
            Some((entry.get("matchId")?.as_str()?.to_string(), entry.get("raw")?.clone()))
        }).collect();
        let mut matches = Vec::with_capacity(match_ids.len());
        let mut newly_fetched = 0usize;
        for id in match_ids.iter().filter_map(Value::as_str) {
            if let Some(cached) = cached_by_id.get(id) {
                matches.push((*cached).clone());
            } else if let Some(raw) = raw_by_id.get(id) {
                matches.push(parse_match_v1_json(id, raw)?);
                newly_fetched += 1;
            }
        }
        matches.sort_by(|a, b| b.game_datetime.cmp(&a.game_datetime));
        let rate_limited = data.get("rateLimited").and_then(Value::as_bool).unwrap_or(false);
        let status_message = Some(if rate_limited {
            format!("Đã tải {} trận TFT qua Riot Proxy (tạm dừng do Riot API giới hạn tốc độ 429)", matches.len())
        } else if matches.is_empty() {
            "Chưa có trận TFT gần đây trên Riot API".to_string()
        } else {
            format!("Đã đồng bộ {} trận TFT qua Riot Proxy ({} mới tải)", matches.len(), newly_fetched)
        });
        Ok(MatchHistoryPayload {
            riot_id: data.get("riotId").and_then(Value::as_str).unwrap_or(riot_id).to_string(),
            region: platform.to_string(),
            puuid: data.get("puuid").and_then(Value::as_str).map(str::to_string),
            matches,
            last_synced_ms: SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64),
            status_message,
        })
    }

    pub fn sync_player(
        &self,
        riot_id: &str,
        platform: &str,
        api_key: Option<&str>,
    ) -> anyhow::Result<RiotApiSyncResult> {
        let (game_name, tag_line) = parse_riot_id(riot_id).ok_or_else(|| {
            anyhow::anyhow!("Riot ID không hợp lệ. Hãy nhập dạng Ten#Tag (ví dụ: tducn#2111).")
        })?;
        let platform = normalize_platform(platform)?;
        if self.proxy_url.is_some() && api_key.map(str::trim).filter(|key| !key.is_empty()).is_none() {
            return self.sync_player_via_proxy(riot_id, &platform);
        }
        let api_key = api_key.map(str::trim).filter(|key| !key.is_empty()).ok_or_else(|| {
            anyhow::anyhow!("Chưa cấu hình Riot API Key hoặc Riot Proxy. Hãy nhập key hoặc đặt TFT_RIOT_PROXY_URL.")
        })?;
        let regional = regional_host_for_platform(&platform);

        // 1. Account-v1: resolve Riot ID -> puuid + canonical casing.
        let account_url = format!(
            "https://{regional}.api.riotgames.com/riot/account/v1/accounts/by-riot-id/{}/{}",
            percent_encode_path_segment(&game_name),
            percent_encode_path_segment(&tag_line),
        );
        let account_resp = self
            .client
            .get(&account_url)
            .header("X-Riot-Token", api_key)
            .send()
            .map_err(|e| anyhow::anyhow!("Không thể kết nối Riot Account API: {e}"))?;
        if !account_resp.status().is_success() {
            return Err(describe_riot_http_error(
                account_resp.status(),
                &format!("Không tìm thấy Riot ID '{game_name}#{tag_line}' trên cụm {regional}"),
            ));
        }
        let account_json: Value = account_resp
            .json()
            .map_err(|e| anyhow::anyhow!("Lỗi đọc dữ liệu Riot Account API: {e}"))?;
        let (puuid, canon_game, canon_tag) = parse_account_v1_json(&account_json)?;
        let canon_riot_id = format!("{canon_game}#{canon_tag}");

        // 2. TFT-League-v1: ranked tier / LP / W-L.
        let league_url = format!(
            "https://{platform}.api.riotgames.com/tft/league/v1/by-puuid/{}",
            percent_encode_path_segment(&puuid)
        );
        let league_resp = self
            .client
            .get(&league_url)
            .header("X-Riot-Token", api_key)
            .send()
            .map_err(|e| anyhow::anyhow!("Không thể kết nối Riot TFT League API: {e}"))?;
        let league_entry = if league_resp.status() == StatusCode::NOT_FOUND {
            None
        } else if !league_resp.status().is_success() {
            return Err(describe_riot_http_error(
                league_resp.status(),
                &format!("Lỗi lấy hạng TFT trên máy chủ {}", platform.to_uppercase()),
            ));
        } else {
            let league_json: Value = league_resp
                .json()
                .map_err(|e| anyhow::anyhow!("Lỗi đọc dữ liệu Riot TFT League API: {e}"))?;
            parse_tft_league_v1_json(&league_json)?
        };

        // 3. Spectator-TFT-v5: active game + 8-player lobby (404 = not in game, not an error).
        let spectator_url = format!(
            "https://{platform}.api.riotgames.com/lol/spectator/tft/v5/active-games/by-puuid/{}",
            percent_encode_path_segment(&puuid)
        );
        let mut in_active_game = None;
        let mut active_game_id = None;
        let mut lobby_players = Vec::new();
        let mut spectator_note: Option<String> = None;

        match self
            .client
            .get(&spectator_url)
            .header("X-Riot-Token", api_key)
            .send()
        {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(spec_json) = resp.json::<Value>() {
                    if let Ok((gid, players)) =
                        parse_spectator_tft_v5_json(&spec_json, &puuid, &canon_riot_id)
                    {
                        in_active_game = Some(true);
                        active_game_id = Some(gid);
                        lobby_players = players;
                    }
                }
            }
            Ok(resp) if resp.status() == StatusCode::NOT_FOUND => {
                in_active_game = Some(false);
            }
            Ok(resp) if resp.status() == StatusCode::FORBIDDEN => {
                spectator_note = Some("API key không có quyền spectator-tft-v5".to_string());
            }
            Ok(resp) if resp.status() == StatusCode::TOO_MANY_REQUESTS => {
                spectator_note = Some("Spectator API tạm giới hạn tốc độ (429)".to_string());
            }
            Ok(resp) => {
                spectator_note = Some(format!("Spectator API HTTP {}", resp.status().as_u16()));
            }
            Err(_) => {
                spectator_note = Some("Không kiểm tra được trạng thái trận hiện tại".to_string());
            }
        }

        let status_message = if let Some(note) = spectator_note {
            Some(format!("Đã đồng bộ Riot API · {note}"))
        } else if in_active_game == Some(true) {
            Some(format!(
                "Đã đồng bộ Riot API · Đang trong trận ({} người chơi)",
                lobby_players.len()
            ))
        } else if league_entry.is_some() {
            Some("Đã đồng bộ Riot API · Hiện không trong trận".to_string())
        } else {
            Some("Đã đồng bộ Riot API · Chưa có hạng TFT mùa này".to_string())
        };

        let (tier, rank, league_points, wins, losses) = match league_entry {
            Some(e) => (
                Some(e.tier),
                (!e.rank.is_empty()).then_some(e.rank),
                Some(e.league_points),
                Some(e.wins),
                Some(e.losses),
            ),
            None => (None, None, None, None, None),
        };

        Ok(RiotApiSyncResult {
            identity: PlayerIdentity {
                riot_id: canon_riot_id,
                game_name: canon_game,
                tag_line: canon_tag,
                region: platform,
                source: PlayerIdentitySource::RiotApi,
                puuid: Some(puuid),
                tier,
                rank,
                league_points,
                wins,
                losses,
                in_active_game,
                active_game_id,
                api_key_configured: true,
                status_message,
            },
            lobby_players,
        })
    }

    /// Fetch official Riot `tft-match-v1` match history for a player, reusing already-cached matches.
    pub fn fetch_match_history(
        &self,
        riot_id: &str,
        platform: &str,
        api_key: Option<&str>,
        cached_matches: &[MatchRecord],
        count: u8,
    ) -> anyhow::Result<MatchHistoryPayload> {
        let (game_name, tag_line) = parse_riot_id(riot_id).ok_or_else(|| {
            anyhow::anyhow!("Riot ID không hợp lệ. Hãy nhập dạng Ten#Tag (ví dụ: tducn#2111).")
        })?;
        let platform = normalize_platform(platform)?;
        if self.proxy_url.is_some() && api_key.map(str::trim).filter(|key| !key.is_empty()).is_none() {
            return self.fetch_match_history_via_proxy(riot_id, &platform, cached_matches, count);
        }
        let api_key = api_key.map(str::trim).filter(|key| !key.is_empty()).ok_or_else(|| {
            anyhow::anyhow!("Chưa cấu hình Riot API Key hoặc Riot Proxy. Hãy nhập key hoặc đặt TFT_RIOT_PROXY_URL.")
        })?;
        let account_regional = regional_host_for_platform(&platform);
        let match_regional = match_regional_host_for_platform(&platform);
        let limit = count.clamp(1, 15);

        // 1. Account-v1: resolve Riot ID -> puuid.
        let account_url = format!(
            "https://{account_regional}.api.riotgames.com/riot/account/v1/accounts/by-riot-id/{}/{}",
            percent_encode_path_segment(&game_name),
            percent_encode_path_segment(&tag_line),
        );
        let account_resp = self
            .client
            .get(&account_url)
            .header("X-Riot-Token", api_key)
            .send()
            .map_err(|e| anyhow::anyhow!("Không thể kết nối Riot Account API: {e}"))?;
        if !account_resp.status().is_success() {
            return Err(describe_riot_http_error(
                account_resp.status(),
                &format!("Không tìm thấy Riot ID '{game_name}#{tag_line}' trên cụm {account_regional}"),
            ));
        }
        let account_json: Value = account_resp
            .json()
            .map_err(|e| anyhow::anyhow!("Lỗi đọc dữ liệu Riot Account API: {e}"))?;
        let (puuid, canon_game, canon_tag) = parse_account_v1_json(&account_json)?;
        let canon_riot_id = format!("{canon_game}#{canon_tag}");

        // 2. tft-match-v1: fetch recent match IDs on the match regional host (`sea` for vn2).
        let ids_url = format!(
            "https://{match_regional}.api.riotgames.com/tft/match/v1/matches/by-puuid/{}/ids?start=0&count={limit}",
            percent_encode_path_segment(&puuid),
        );
        let ids_resp = self
            .client
            .get(&ids_url)
            .header("X-Riot-Token", api_key)
            .send()
            .map_err(|e| anyhow::anyhow!("Không thể kết nối Riot Match History API: {e}"))?;
        if !ids_resp.status().is_success() {
            return Err(describe_riot_http_error(
                ids_resp.status(),
                &format!("Lỗi lấy danh sách trận TFT trên cụm {match_regional}"),
            ));
        }
        let match_ids: Vec<String> = ids_resp
            .json()
            .map_err(|e| anyhow::anyhow!("Lỗi đọc danh sách match IDs từ Riot API: {e}"))?;

        let cached_by_id: HashMap<&str, &MatchRecord> = cached_matches
            .iter()
            .map(|m| (m.match_id.as_str(), m))
            .collect();

        let mut matches = Vec::with_capacity(match_ids.len());
        let mut newly_fetched = 0usize;
        let mut rate_limited = false;

        for mid in &match_ids {
            if let Some(existing) = cached_by_id.get(mid.as_str()) {
                matches.push((*existing).clone());
                continue;
            }
            let detail_url = format!(
                "https://{match_regional}.api.riotgames.com/tft/match/v1/matches/{}",
                percent_encode_path_segment(mid),
            );
            let resp = match self
                .client
                .get(&detail_url)
                .header("X-Riot-Token", api_key)
                .send()
            {
                Ok(r) => r,
                Err(_) => break,
            };
            if resp.status() == StatusCode::TOO_MANY_REQUESTS {
                rate_limited = true;
                break;
            }
            if matches!(
                resp.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            ) {
                return Err(describe_riot_http_error(
                    resp.status(),
                    "Riot API Key không hợp lệ khi tải chi tiết trận",
                ));
            }
            if !resp.status().is_success() {
                continue;
            }
            if let Ok(json) = resp.json::<Value>() {
                if let Ok(record) = parse_match_v1_json(mid, &json) {
                    matches.push(record);
                    newly_fetched += 1;
                }
            }
        }

        matches.sort_by(|a, b| b.game_datetime.cmp(&a.game_datetime));

        let last_synced_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_millis() as u64);

        let status_message = if rate_limited {
            Some(format!(
                "Đã tải {} trận TFT (tạm dừng do Riot API giới hạn tốc độ 429)",
                matches.len()
            ))
        } else if matches.is_empty() {
            Some("Chưa có trận TFT gần đây trên Riot API".to_string())
        } else {
            Some(format!(
                "Đã đồng bộ {} trận TFT gần nhất ({} mới tải)",
                matches.len(),
                newly_fetched
            ))
        };

        Ok(MatchHistoryPayload {
            riot_id: canon_riot_id,
            region: platform,
            puuid: Some(puuid),
            matches,
            last_synced_ms,
            status_message,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn local_proxy(body: &'static str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let size = stream.read(&mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..size]).to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
            request
        });
        (format!("http://{address}"), server)
    }

    #[test]
    fn riot_proxy_sync_works_without_a_local_api_key() {
        let (proxy_url, server) = local_proxy(
            r#"{"account":{"puuid":"p1","gameName":"tducn","tagLine":"2111"},"league":[],"spectatorStatus":404,"spectator":null}"#,
        );
        let client = RiotApiClient {
            client: reqwest::blocking::Client::new(),
            proxy_url: Some(proxy_url),
        };
        let result = client.sync_player("tducn#2111", "vn2", None).unwrap();
        let request = server.join().unwrap();
        assert!(request.starts_with("GET /v1/player?riotId=tducn%232111&region=vn2 "));
        assert!(!request.to_ascii_lowercase().contains("x-riot-token"));
        assert_eq!(result.identity.puuid.as_deref(), Some("p1"));
        assert_eq!(result.identity.api_key_configured, true);
        assert_eq!(result.identity.in_active_game, Some(false));
    }

    #[test]
    fn riot_proxy_match_history_parses_cached_protocol_without_a_local_key() {
        let (proxy_url, server) = local_proxy(
            r#"{"puuid":"p1","riotId":"tducn#2111","matchIds":["VN2_1"],"matches":[{"matchId":"VN2_1","raw":{"metadata":{"match_id":"VN2_1"},"info":{"game_datetime":1,"game_length":120.0,"queue_id":1100,"tft_set_number":19,"tft_game_type":"standard","participants":[]}}}],"rateLimited":false}"#,
        );
        let client = RiotApiClient {
            client: reqwest::blocking::Client::new(),
            proxy_url: Some(proxy_url),
        };
        let payload = client.fetch_match_history("tducn#2111", "vn2", None, &[], 10).unwrap();
        let request = server.join().unwrap();
        assert!(request.starts_with("GET /v1/matches?riotId=tducn%232111&region=vn2&count=10&exclude= "));
        assert!(!request.to_ascii_lowercase().contains("x-riot-token"));
        assert_eq!(payload.puuid.as_deref(), Some("p1"));
        assert_eq!(payload.matches.len(), 1);
        assert_eq!(payload.matches[0].match_id, "VN2_1");
    }

    #[test]
    fn parses_riot_id_and_rejects_malformed() {
        assert_eq!(
            parse_riot_id("tducn#2111"),
            Some(("tducn".to_string(), "2111".to_string()))
        );
        assert_eq!(
            parse_riot_id("  Tài Khoản # VN2 "),
            Some(("Tài Khoản".to_string(), "VN2".to_string()))
        );
        for bad in ["", "tducn", "#2111", "tducn#", "a#b#c", "   #   "] {
            assert_eq!(parse_riot_id(bad), None, "should reject {bad:?}");
        }
    }

    #[test]
    fn maps_platform_to_account_v1_regional_host() {
        assert_eq!(regional_host_for_platform("vn2"), "asia");
        assert_eq!(regional_host_for_platform("VN2"), "asia");
        assert_eq!(regional_host_for_platform("kr"), "asia");
        assert_eq!(regional_host_for_platform("sg2"), "asia");
        assert_eq!(regional_host_for_platform("na1"), "americas");
        assert_eq!(regional_host_for_platform("br1"), "americas");
        assert_eq!(regional_host_for_platform("euw1"), "europe");
        assert_eq!(regional_host_for_platform("me1"), "europe");
    }

    #[test]
    fn encodes_url_path_segments_and_base64() {
        assert_eq!(percent_encode_path_segment("tducn"), "tducn");
        assert_eq!(percent_encode_path_segment("Đấu Sĩ"), "%C4%90%E1%BA%A5u%20S%C4%A9");
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"riot:secret123"), "cmlvdDpzZWNyZXQxMjM=");
    }

    #[test]
    fn parses_lcu_lockfile_and_current_summoner() {
        let lock = parse_lockfile("LeagueClient:12345:54321:abcDEF_99:https\r\n")
            .expect("valid lockfile");
        assert_eq!(lock.name, "LeagueClient");
        assert_eq!(lock.pid, 12345);
        assert_eq!(lock.port, 54321);
        assert_eq!(lock.password, "abcDEF_99");
        assert_eq!(lock.protocol, "https");

        assert!(parse_lockfile("LeagueClient:bad:54321:pass:https").is_none());
        assert!(parse_lockfile("LeagueClient:123:0:pass:https").is_none());
        assert!(parse_lockfile("LeagueClient:123:54321:pass:ftp").is_none());

        let summoner = serde_json::json!({
            "gameName": "tducn",
            "tagLine": "2111",
            "puuid": "puuid-abc-123"
        });
        let detected = parse_lcu_current_summoner_json(&summoner).expect("parse LCU summoner");
        assert_eq!(detected.riot_id, "tducn#2111");
        assert_eq!(detected.puuid.as_deref(), Some("puuid-abc-123"));
    }

    #[test]
    fn parses_account_league_and_spectator_payloads() {
        let account = serde_json::json!({
            "puuid": "p-tducn-001",
            "gameName": "tducn",
            "tagLine": "2111"
        });
        let (puuid, game, tag) = parse_account_v1_json(&account).expect("parse account-v1");
        assert_eq!((puuid.as_str(), game.as_str(), tag.as_str()), ("p-tducn-001", "tducn", "2111"));

        let leagues = serde_json::json!([
            { "queueType": "RANKED_TFT_DOUBLE_UP", "tier": "GOLD", "rank": "II", "leaguePoints": 40, "wins": 10, "losses": 8 },
            { "queueType": "RANKED_TFT", "tier": "DIAMOND", "rank": "IV", "leaguePoints": 72, "wins": 54, "losses": 41 }
        ]);
        let ranked = parse_tft_league_v1_json(&leagues)
            .expect("parse tft-league-v1")
            .expect("ranked entry");
        assert_eq!(ranked.tier, "DIAMOND");
        assert_eq!(ranked.rank, "IV");
        assert_eq!(ranked.league_points, 72);
        assert_eq!(ranked.wins, 54);
        assert_eq!(ranked.losses, 41);

        assert!(parse_tft_league_v1_json(&serde_json::json!([])).unwrap().is_none());

        let spectator = serde_json::json!({
            "gameId": 9876543210u64,
            "participants": [
                { "puuid": "p-tducn-001", "riotId": "tducn#2111" },
                { "puuid": "p-opp-002", "riotId": "ChallengerVN#VN2" },
                { "puuid": "p-opp-003" }
            ]
        });
        let (game_id, players) =
            parse_spectator_tft_v5_json(&spectator, "p-tducn-001", "tducn#2111")
                .expect("parse spectator-tft-v5");
        assert_eq!(game_id, 9876543210);
        assert_eq!(players.len(), 3);
        assert!(players[0].is_self);
        assert_eq!(players[0].riot_id, "tducn#2111");
        assert_eq!(players[0].source, "riot_spectator");
        assert!(!players[1].is_self);
        assert_eq!(players[1].riot_id, "ChallengerVN#VN2");
        assert_eq!(players[2].riot_id, "Người chơi #3");
    }

    #[test]
    fn maps_platform_to_match_v1_regional_host() {
        assert_eq!(match_regional_host_for_platform("vn2"), "sea");
        assert_eq!(match_regional_host_for_platform("VN2"), "sea");
        assert_eq!(match_regional_host_for_platform("sg2"), "sea");
        assert_eq!(match_regional_host_for_platform("tw2"), "sea");
        assert_eq!(match_regional_host_for_platform("th2"), "sea");
        assert_eq!(match_regional_host_for_platform("ph2"), "sea");
        assert_eq!(match_regional_host_for_platform("oc1"), "sea");
        assert_eq!(match_regional_host_for_platform("kr"), "asia");
        assert_eq!(match_regional_host_for_platform("jp1"), "asia");
        assert_eq!(match_regional_host_for_platform("na1"), "americas");
        assert_eq!(match_regional_host_for_platform("br1"), "americas");
        assert_eq!(match_regional_host_for_platform("euw1"), "europe");
        assert_eq!(match_regional_host_for_platform("me1"), "europe");
    }

    #[test]
    fn parses_tft_match_v1_payload_including_null_augments() {
        let raw = serde_json::json!({
            "metadata": {
                "data_version": "6",
                "match_id": "VN2_999111222"
            },
            "info": {
                "game_datetime": 1733700000000u64,
                "game_length": 2048.5,
                "queue_id": 1100,
                "tft_set_number": 19,
                "tft_game_type": "standard",
                "participants": [
                    {
                        "puuid": "p-opp-2",
                        "riotIdGameName": "RivalVN",
                        "riotIdTagline": "VN2",
                        "placement": 4,
                        "level": 8,
                        "gold_left": 2,
                        "last_round": 33,
                        "time_eliminated": 1820.25,
                        "total_damage_to_players": 94,
                        "players_eliminated": 1,
                        "win": false,
                        "traits": [
                            { "name": "DA_Bodyguard19", "num_units": 4, "style": 2, "tier_current": 2, "tier_total": 3 }
                        ],
                        "units": [
                            { "character_id": "DA_Annie19", "tier": 3, "rarity": 1, "itemNames": ["TFT_Item_BlueBuff"] }
                        ]
                    },
                    {
                        "puuid": "p-tducn-1",
                        "riotIdGameName": "tducn",
                        "riotIdTagline": "2111",
                        "placement": 1,
                        "level": 9,
                        "gold_left": 18,
                        "last_round": 38,
                        "time_eliminated": 2048.5,
                        "total_damage_to_players": 172,
                        "players_eliminated": 4,
                        "win": true,
                        "augments": null,
                        "traits": [
                            { "name": "DA_KDA19", "num_units": 5, "style": 3, "tier_current": 2, "tier_total": 3 }
                        ],
                        "units": [
                            {
                                "character_id": "DA_19_Ahri",
                                "tier": 2,
                                "rarity": 4,
                                "itemNames": ["TFT_Item_SpearOfShojin", "TFT_Item_JeweledGauntlet"]
                            }
                        ]
                    }
                ]
            }
        });

        let rec = parse_match_v1_json("fallback_id", &raw).expect("parse match-v1");
        assert_eq!(rec.match_id, "VN2_999111222");
        assert_eq!(rec.game_datetime, 1733700000000);
        assert_eq!(rec.queue_id, 1100);
        assert_eq!(rec.tft_set_number, 19);
        assert_eq!(rec.tft_game_type, "standard");
        assert_eq!(rec.participants.len(), 2);

        // Sorted by placement ascending (1st before 4th)
        let winner = &rec.participants[0];
        assert_eq!(winner.placement, 1);
        assert_eq!(winner.riot_id, "tducn#2111");
        assert!(winner.win);
        assert!(winner.augments.is_empty(), "augments: null must parse as empty Vec");
        assert_eq!(winner.traits[0].name, "DA_KDA19");
        assert_eq!(winner.units[0].character_id, "DA_19_Ahri");
        assert_eq!(winner.units[0].item_names.len(), 2);

        let fourth = &rec.participants[1];
        assert_eq!(fourth.placement, 4);
        assert_eq!(fourth.riot_id, "RivalVN#VN2");
        assert!(!fourth.win);
        assert!(fourth.augments.is_empty(), "missing augments must parse as empty Vec");
    }
}
