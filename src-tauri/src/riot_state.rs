use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tft_core::{
    normalize_platform, parse_riot_id, resolve_riot_proxy_url, LcuDetectedPlayer, LiveGameState,
    LobbyPlayer, MatchHistoryPayload, PlayerIdentity, PlayerIdentitySource, RiotApiSyncResult,
    DEFAULT_PLATFORM, DEFAULT_RIOT_ID,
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

/// Normalize a Riot ID to its canonical lookup key (game name before `#`, lowercased).
fn lobby_player_key(riot_id: &str) -> String {
    riot_id
        .split('#')
        .next()
        .unwrap_or(riot_id)
        .trim()
        .to_ascii_lowercase()
}

/// Merge two lobby rosters field-by-field so OCR HP/dead state is never wiped
/// when Riot Spectator/Live API returns players with `hp: None` (SYS-03).
pub fn merge_lobby_rosters(primary: &[LobbyPlayer], secondary: &[LobbyPlayer]) -> Vec<LobbyPlayer> {
    let mut merged: Vec<LobbyPlayer> = primary.to_vec();
    for sec in secondary {
        let sec_key = lobby_player_key(&sec.riot_id);
        if sec_key.is_empty() {
            continue;
        }
        if let Some(existing) = merged.iter_mut().find(|p| {
            p.riot_id.eq_ignore_ascii_case(&sec.riot_id) || lobby_player_key(&p.riot_id) == sec_key
        }) {
            if sec.riot_id.contains('#') && !existing.riot_id.contains('#') {
                existing.riot_id = sec.riot_id.clone();
            }
            if existing.hp.is_none() {
                existing.hp = sec.hp;
            }
            if existing.level.is_none() {
                existing.level = sec.level;
            }
            existing.is_self = existing.is_self || sec.is_self;
            existing.is_dead = existing.is_dead || sec.is_dead || existing.hp == Some(0);
        } else if merged.len() < 8 {
            merged.push(sec.clone());
        }
    }
    merged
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
    let self_game = self_riot_id
        .split('#')
        .next()
        .unwrap_or(self_riot_id)
        .trim();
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
            && (trimmed.eq_ignore_ascii_case(self_riot_id)
                || trimmed.eq_ignore_ascii_case(self_game));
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
    let (cfg_game, cfg_tag) =
        parse_riot_id(&config.riot_id).unwrap_or_else(|| ("tducn".to_string(), "2111".to_string()));
    let cfg_riot_id = format!("{cfg_game}#{cfg_tag}");
    let cfg_region =
        normalize_platform(&config.region).unwrap_or_else(|_| DEFAULT_PLATFORM.to_string());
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
            riot_id,
            game_name,
            tag_line,
            cfg_region,
            PlayerIdentitySource::LiveClientApi,
            None,
            Some(true),
            api_key_configured,
            api_access_mode,
            status_message,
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
            lcu_player.riot_id.clone(),
            lcu_player.game_name.clone(),
            lcu_player.tag_line.clone(),
            cfg_region,
            PlayerIdentitySource::LcuLockfile,
            lcu_player.puuid.clone(),
            None,
            api_key_configured,
            api_access_mode,
            status_message,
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
                game_state.lobby_players = merge_lobby_rosters(&s.lobby_players, &ocr_lobby);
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
                merge_lobby_rosters(&s.lobby_players, &ocr_lobby)
            };
            return;
        }
    }

    game_state.player = blank_player_identity(
        cfg_riot_id,
        cfg_game,
        cfg_tag,
        cfg_region,
        PlayerIdentitySource::PinnedDefault,
        None,
        None,
        api_key_configured,
        api_access_mode,
        status_message,
    );
    game_state.lobby_players = ocr_lobby;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tft_core::*;

    fn sample_synced() -> RiotApiSyncResult {
        RiotApiSyncResult {
            identity: PlayerIdentity {
                riot_id: "tducn#2111".to_string(),
                game_name: "tducn".to_string(),
                tag_line: "2111".to_string(),
                region: "vn2".to_string(),
                source: PlayerIdentitySource::RiotApi,
                puuid: Some("puuid-1".to_string()),
                tier: Some("DIAMOND".to_string()),
                rank: Some("II".to_string()),
                league_points: Some(64),
                wins: Some(40),
                losses: Some(32),
                in_active_game: Some(true),
                active_game_id: Some(777),
                api_key_configured: true,
                api_access_mode: "proxy".to_string(),
                status_message: Some("Đã đồng bộ Riot API".to_string()),
            },
            lobby_players: vec![
                LobbyPlayer {
                    riot_id: "tducn#2111".to_string(),
                    is_self: true,
                    is_dead: false,
                    hp: None,
                    level: None,
                    source: "riot_spectator".to_string(),
                },
                LobbyPlayer {
                    riot_id: "Enemy#VN2".to_string(),
                    is_self: false,
                    is_dead: false,
                    hp: None,
                    level: None,
                    source: "riot_spectator".to_string(),
                },
            ],
        }
    }

    #[test]
    fn merge_player_identity_respects_four_tier_priority() {
        let cfg = RiotPlayerConfig::default();
        let synced = sample_synced();
        let lcu = LcuDetectedPlayer {
            riot_id: "tducn#2111".to_string(),
            game_name: "tducn".to_string(),
            tag_line: "2111".to_string(),
            puuid: Some("puuid-1".to_string()),
        };

        let mut s4 = LiveGameState::disconnected();
        merge_player_identity(&mut s4, &cfg, None, None, None, false, "none");
        assert_eq!(s4.player.riot_id, "tducn#2111");
        assert_eq!(s4.player.region, "vn2");
        assert_eq!(s4.player.source, PlayerIdentitySource::PinnedDefault);
        assert!(s4.lobby_players.is_empty());

        let mut s3 = LiveGameState::disconnected();
        merge_player_identity(&mut s3, &cfg, None, Some(&synced), None, true, "proxy");
        assert_eq!(s3.player.source, PlayerIdentitySource::RiotApi);
        assert_eq!(s3.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s3.player.api_access_mode, "proxy");
        assert_eq!(s3.lobby_players.len(), 2);

        let mut s2 = LiveGameState::disconnected();
        merge_player_identity(
            &mut s2,
            &cfg,
            Some(&lcu),
            Some(&synced),
            None,
            true,
            "proxy",
        );
        assert_eq!(s2.player.source, PlayerIdentitySource::LcuLockfile);
        assert_eq!(s2.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s2.lobby_players.len(), 2);

        let mut s1 = LiveGameState::disconnected();
        s1.live_api_connected = true;
        s1.player.riot_id = String::new();
        s1.lobby_players = vec![LobbyPlayer {
            riot_id: "tducn#2111".to_string(),
            is_self: true,
            is_dead: false,
            hp: Some(92),
            level: Some(7),
            source: "live_api".to_string(),
        }];
        merge_player_identity(
            &mut s1,
            &cfg,
            Some(&lcu),
            Some(&synced),
            None,
            true,
            "proxy",
        );
        assert_eq!(s1.player.source, PlayerIdentitySource::LiveClientApi);
        assert_eq!(s1.player.riot_id, "tducn#2111");
        assert_eq!(s1.player.tier.as_deref(), Some("DIAMOND"));
        assert_eq!(s1.player.in_active_game, Some(true));
        assert_eq!(s1.lobby_players.len(), 1);
        assert_eq!(s1.lobby_players[0].source, "live_api");
        assert_eq!(s1.lobby_players[0].hp, Some(92));
    }

    #[test]
    fn merge_ocr_sidebar_updates_existing_hp_and_appends_new_players() {
        let mut lobby = vec![LobbyPlayer {
            riot_id: "tducn#2111".to_string(),
            is_self: true,
            is_dead: false,
            hp: None,
            level: Some(6),
            source: "live_api".to_string(),
        }];
        merge_ocr_sidebar_lobby(
            &mut lobby,
            &[
                ("tducn".to_string(), Some(88)),
                ("RivalVN".to_string(), Some(64)),
                ("Eliminated".to_string(), Some(0)),
            ],
            "tducn#2111",
        );
        assert_eq!(lobby.len(), 3);
        assert_eq!(lobby[0].hp, Some(88));
        assert_eq!(lobby[1].riot_id, "RivalVN");
        assert_eq!(lobby[1].hp, Some(64));
        assert_eq!(lobby[1].source, "ocr_sidebar");
        assert!(lobby[2].is_dead);
    }

    #[test]
    fn merge_player_identity_preserves_ocr_hp_across_lcu_and_riot_api_branches() {
        let cfg = RiotPlayerConfig::default();
        let synced = sample_synced();
        let lcu = LcuDetectedPlayer {
            riot_id: "tducn#2111".to_string(),
            game_name: "tducn".to_string(),
            tag_line: "2111".to_string(),
            puuid: Some("puuid-1".to_string()),
        };

        let mut state_lcu = LiveGameState::disconnected();
        state_lcu.lobby_players = vec![LobbyPlayer {
            riot_id: "Enemy".to_string(),
            is_self: false,
            is_dead: false,
            hp: Some(97),
            level: None,
            source: "ocr_sidebar".to_string(),
        }];
        merge_player_identity(
            &mut state_lcu,
            &cfg,
            Some(&lcu),
            Some(&synced),
            None,
            true,
            "proxy",
        );
        let enemy_lcu = state_lcu
            .lobby_players
            .iter()
            .find(|p| p.riot_id.starts_with("Enemy"))
            .expect("enemy merged");
        assert_eq!(enemy_lcu.riot_id, "Enemy#VN2");
        assert_eq!(enemy_lcu.hp, Some(97));

        let mut state_api = LiveGameState::disconnected();
        state_api.lobby_players = vec![LobbyPlayer {
            riot_id: "Enemy".to_string(),
            is_self: false,
            is_dead: false,
            hp: Some(81),
            level: None,
            source: "ocr_sidebar".to_string(),
        }];
        merge_player_identity(
            &mut state_api,
            &cfg,
            None,
            Some(&synced),
            None,
            true,
            "proxy",
        );
        let enemy_api = state_api
            .lobby_players
            .iter()
            .find(|p| p.riot_id.starts_with("Enemy"))
            .expect("enemy merged");
        assert_eq!(enemy_api.hp, Some(81));
    }

    #[test]
    fn riot_player_config_defaults_and_recovers_from_invalid_json() {
        let missing = std::env::temp_dir().join(format!(
            "tft_overlay_riot_cfg_test_{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);
        let default_cfg = load_riot_player_config(&missing);
        assert_eq!(default_cfg.riot_id, DEFAULT_RIOT_ID);
        assert_eq!(default_cfg.region, DEFAULT_PLATFORM);
        assert!(default_cfg.api_key.is_none());

        std::fs::write(&missing, "{corrupt json").unwrap();
        let recovered = load_riot_player_config(&missing);
        assert_eq!(recovered.riot_id, DEFAULT_RIOT_ID);
        assert_eq!(recovered.region, DEFAULT_PLATFORM);

        std::fs::write(
            &missing,
            r#"{"riotId":"tducn#2111","region":"VN2","apiKey":"RGAPI-test-123"}"#,
        )
        .unwrap();
        let loaded = load_riot_player_config(&missing);
        assert_eq!(loaded.riot_id, "tducn#2111");
        assert_eq!(loaded.region, "vn2");
        assert_eq!(loaded.api_key.as_deref(), Some("RGAPI-test-123"));
        let _ = std::fs::remove_file(&missing);
    }

    #[test]
    fn match_history_cache_loads_roundtrip_and_ignores_corrupt() {
        let path = std::env::temp_dir().join(format!(
            "tft_overlay_match_cache_test_{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        assert!(load_match_history_cache(&path).is_none());

        std::fs::write(&path, "not valid json").unwrap();
        assert!(load_match_history_cache(&path).is_none());

        let mut payload = MatchHistoryPayload::empty("tducn#2111", "vn2");
        payload.puuid = Some("puuid-1".to_string());
        payload.last_synced_ms = Some(1733700000000);
        save_json_atomic(&path, &payload).unwrap();
        let loaded = load_match_history_cache(&path).expect("load saved match cache");
        assert_eq!(loaded, payload);
        let _ = std::fs::remove_file(&path);
    }
}
