use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tft_core::{
    DEFAULT_PLATFORM, DEFAULT_RIOT_ID, LcuDetectedPlayer, LiveGameState, LobbyPlayer,
    MatchHistoryPayload, PlayerIdentity, PlayerIdentitySource, RiotApiSyncResult,
    normalize_platform, parse_riot_id, resolve_riot_proxy_url,
};

fn default_riot_id_string() -> String {
    DEFAULT_RIOT_ID.to_string()
}

fn default_platform_string() -> String {
    DEFAULT_PLATFORM.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiotPlayerConfig {
    #[serde(default = "default_riot_id_string")]
    pub riot_id: String,
    #[serde(default = "default_platform_string")]
    pub region: String,
    #[serde(default)]
    pub api_key: Option<String>,
}

impl Default for RiotPlayerConfig {
    fn default() -> Self {
        Self {
            riot_id: DEFAULT_RIOT_ID.to_string(),
            region: DEFAULT_PLATFORM.to_string(),
            api_key: None,
        }
    }
}

impl RiotPlayerConfig {
    pub fn effective_api_key(&self) -> Option<String> {
        self.api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| {
                std::env::var("RIOT_API_KEY")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
    }

    pub fn api_access_mode(&self) -> &'static str {
        if self.effective_api_key().is_some() {
            "personal_key"
        } else if resolve_riot_proxy_url().is_some() {
            "proxy"
        } else {
            "none"
        }
    }

    pub fn has_riot_api_access(&self) -> bool {
        self.api_access_mode() != "none"
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("tft-overlay-vn")
}

pub fn riot_player_config_path() -> PathBuf {
    data_dir().join("riot_player.json")
}

pub fn match_history_cache_path() -> PathBuf {
    data_dir().join("match_history_cache.json")
}

pub fn load_match_history_cache(path: &Path) -> Option<MatchHistoryPayload> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<MatchHistoryPayload>(&raw).ok()
}

pub fn load_riot_player_config(path: &Path) -> RiotPlayerConfig {
    let Some(raw) = std::fs::read_to_string(path).ok() else {
        return RiotPlayerConfig::default();
    };
    let Ok(mut cfg) = serde_json::from_str::<RiotPlayerConfig>(&raw) else {
        return RiotPlayerConfig::default();
    };
    if let Some((g, t)) = parse_riot_id(&cfg.riot_id) {
        cfg.riot_id = format!("{g}#{t}");
    } else {
        cfg.riot_id = DEFAULT_RIOT_ID.to_string();
    }
    cfg.region = normalize_platform(&cfg.region).unwrap_or_else(|_| DEFAULT_PLATFORM.to_string());
    cfg.api_key = cfg
        .api_key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    cfg
}

fn matches_synced_player(
    synced: &RiotApiSyncResult,
    riot_id: &str,
    game_name: &str,
    puuid: Option<&str>,
) -> bool {
    if let Some(p) = puuid {
        if !p.is_empty() && synced.identity.puuid.as_deref() == Some(p) {
            return true;
        }
    }
    if synced.identity.riot_id.eq_ignore_ascii_case(riot_id) {
        return true;
    }
    !riot_id.contains('#')
        && !game_name.is_empty()
        && synced.identity.game_name.eq_ignore_ascii_case(game_name)
}

fn apply_synced_stats(target: &mut PlayerIdentity, synced: &RiotApiSyncResult) {
    if target.puuid.is_none() {
        target.puuid = synced.identity.puuid.clone();
    }
    target.tier = synced.identity.tier.clone();
    target.rank = synced.identity.rank.clone();
    target.league_points = synced.identity.league_points;
    target.wins = synced.identity.wins;
    target.losses = synced.identity.losses;
    if target.in_active_game.is_none() {
        target.in_active_game = synced.identity.in_active_game;
    }
    if target.active_game_id.is_none() {
        target.active_game_id = synced.identity.active_game_id;
    }
}

/// Merge OCR right-sidebar `(name, hp)` observations into `lobby_players`.
pub fn merge_ocr_sidebar_lobby(
    lobby_players: &mut Vec<LobbyPlayer>,
    sidebar_players: &[(String, Option<u8>)],
    self_riot_id: &str,
) {
    if sidebar_players.is_empty() {
        return;
    }
    let self_game = self_riot_id.split('#').next().unwrap_or(self_riot_id).trim();
    for (name, hp) in sidebar_players {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(existing) = lobby_players.iter_mut().find(|lp| {
            let lp_game = lp.riot_id.split('#').next().unwrap_or(&lp.riot_id).trim();
            lp.riot_id.eq_ignore_ascii_case(trimmed) || lp_game.eq_ignore_ascii_case(trimmed)
        }) {
            if let Some(val) = *hp {
                existing.hp = Some(val);
                if val == 0 {
                    existing.is_dead = true;
                }
            }
            continue;
        }
        if lobby_players.len() >= 8 {
            continue;
        }
        let is_self = !self_game.is_empty()
            && (trimmed.eq_ignore_ascii_case(self_riot_id) || trimmed.eq_ignore_ascii_case(self_game));
        lobby_players.push(LobbyPlayer {
            riot_id: trimmed.to_string(),
            is_self,
            is_dead: *hp == Some(0),
            hp: *hp,
            level: None,
            source: "ocr_sidebar".to_string(),
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn blank_player_identity(
    riot_id: String,
    game_name: String,
    tag_line: String,
    region: String,
    source: PlayerIdentitySource,
    puuid: Option<String>,
    in_active_game: Option<bool>,
    api_key_configured: bool,
    api_access_mode: &str,
    status_message: Option<&str>,
) -> PlayerIdentity {
    PlayerIdentity {
        riot_id,
        game_name,
        tag_line,
        region,
        source,
        puuid,
        tier: None,
        rank: None,
        league_points: None,
        wins: None,
        losses: None,
        in_active_game,
        active_game_id: None,
        api_key_configured,
        api_access_mode: api_access_mode.to_string(),
        status_message: status_message.map(str::to_string),
    }
}

/// Merge player identity & lobby roster using priority:
/// 1. Live Client API (`127.0.0.1:2999`)
/// 2. LCU lockfile auto-detection
/// 3. Official Riot Games REST API synced profile & spectator lobby
/// 4. Pinned default (`tducn#2111` on `vn2`, or user-configured Riot ID)
pub fn merge_player_identity(
    game_state: &mut LiveGameState,
    config: &RiotPlayerConfig,
    lcu: Option<&LcuDetectedPlayer>,
    synced: Option<&RiotApiSyncResult>,
    status_message: Option<&str>,
    api_key_configured: bool,
    api_access_mode: &str,
) {
    let (cfg_game, cfg_tag) = parse_riot_id(&config.riot_id)
        .unwrap_or_else(|| ("tducn".to_string(), "2111".to_string()));
    let cfg_riot_id = format!("{cfg_game}#{cfg_tag}");
    let cfg_region = normalize_platform(&config.region)
        .unwrap_or_else(|_| DEFAULT_PLATFORM.to_string());
    let ocr_lobby: Vec<LobbyPlayer> = game_state
        .lobby_players
        .iter()
        .filter(|lp| lp.source == "ocr_sidebar")
        .cloned()
        .collect();

    if game_state.live_api_connected {
        let raw_name = game_state.player.riot_id.trim().to_string();
        let (riot_id, game_name, tag_line) = if raw_name.is_empty() {
            (cfg_riot_id.clone(), cfg_game.clone(), cfg_tag.clone())
        } else if let Some((g, t)) = parse_riot_id(&raw_name) {
            (format!("{g}#{t}"), g, t)
        } else if raw_name.eq_ignore_ascii_case(&cfg_game) {
            (cfg_riot_id.clone(), cfg_game.clone(), cfg_tag.clone())
        } else {
            (raw_name.clone(), raw_name, String::new())
        };

        let mut identity = blank_player_identity(
            riot_id, game_name, tag_line, cfg_region,
            PlayerIdentitySource::LiveClientApi, None, Some(true),
            api_key_configured, api_access_mode, status_message,
        );
        if let Some(s) = synced {
            if matches_synced_player(s, &identity.riot_id, &identity.game_name, None) {
                apply_synced_stats(&mut identity, s);
                if game_state.lobby_players.is_empty() && !s.lobby_players.is_empty() {
                    game_state.lobby_players = s.lobby_players.clone();
                }
            }
        }
        game_state.player = identity;
        return;
    }

    if let Some(lcu_player) = lcu {
        let mut identity = blank_player_identity(
            lcu_player.riot_id.clone(), lcu_player.game_name.clone(), lcu_player.tag_line.clone(), cfg_region,
            PlayerIdentitySource::LcuLockfile, lcu_player.puuid.clone(), None,
            api_key_configured, api_access_mode, status_message,
        );
        if let Some(s) = synced {
            if matches_synced_player(
                s,
                &identity.riot_id,
                &identity.game_name,
                identity.puuid.as_deref(),
            ) {
                apply_synced_stats(&mut identity, s);
                if identity.status_message.is_none() {
                    identity.status_message = s.identity.status_message.clone();
                }
                game_state.lobby_players = s.lobby_players.clone();
            } else {
                game_state.lobby_players = ocr_lobby;
            }
        } else {
            game_state.lobby_players = ocr_lobby;
        }
        game_state.player = identity;
        return;
    }

    if let Some(s) = synced {
        if s.identity.riot_id.eq_ignore_ascii_case(&cfg_riot_id)
            && s.identity.region.eq_ignore_ascii_case(&cfg_region)
        {
            let mut identity = s.identity.clone();
            identity.api_key_configured = api_key_configured;
            identity.api_access_mode = api_access_mode.to_string();
            if let Some(msg) = status_message {
                identity.status_message = Some(msg.to_string());
            }
            game_state.player = identity;
            game_state.lobby_players = if s.lobby_players.is_empty() {
                ocr_lobby
            } else {
                s.lobby_players.clone()
            };
            return;
        }
    }

    game_state.player = blank_player_identity(
        cfg_riot_id, cfg_game, cfg_tag, cfg_region,
        PlayerIdentitySource::PinnedDefault, None, None,
        api_key_configured, api_access_mode, status_message,
    );
    game_state.lobby_players = ocr_lobby;
}
