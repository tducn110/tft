use crate::types::{LobbyPlayer, PlayerIdentity, PlayerIdentitySource};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod client;
mod lcu;
mod parse;
mod platform;
mod types;

pub use client::RiotApiClient;
pub use lcu::{detect_lcu_player, parse_lcu_current_summoner_json, parse_lockfile};
pub use parse::{
    parse_account_v1_json, parse_match_v1_json, parse_spectator_tft_v5_json,
    parse_tft_league_v1_json,
};
pub use platform::{
    base64_encode, match_regional_host_for_platform, normalize_platform, parse_riot_id,
    percent_encode_path_segment, regional_host_for_platform,
};
pub use types::{
    LcuDetectedPlayer, LcuLockfile, MatchHistoryPayload, MatchParticipantRecord, MatchRecord,
    MatchTraitRecord, MatchUnitRecord, RiotApiSyncResult, TftLeagueEntry,
};

pub const DEFAULT_RIOT_ID: &str = "tducn#2111";
pub const DEFAULT_PLATFORM: &str = "vn2";
pub const DEFAULT_RIOT_PROXY_URL: &str =
    "https://tft-overlay-vn-riot-proxy.tft-overlay-vn.workers.dev";

/// Resolve the active Riot Proxy URL:
/// 1. Runtime `TFT_RIOT_PROXY_URL` env var (`off`/`none`/`disabled` explicitly disables proxy)
/// 2. Compile-time `TFT_RIOT_PROXY_URL` env var
/// 3. Built-in public `DEFAULT_RIOT_PROXY_URL` so downloaded Windows builds work out of the box.
pub fn resolve_riot_proxy_url() -> Option<String> {
    let raw = match std::env::var("TFT_RIOT_PROXY_URL") {
        Ok(val) => {
            let t = val.trim();
            if t.eq_ignore_ascii_case("off")
                || t.eq_ignore_ascii_case("none")
                || t.eq_ignore_ascii_case("disabled")
            {
                return None;
            }
            if !t.is_empty() {
                Some(t.to_string())
            } else {
                None
            }
        }
        Err(_) => None,
    }
    .or_else(|| {
        option_env!("TFT_RIOT_PROXY_URL")
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    })
    .unwrap_or_else(|| DEFAULT_RIOT_PROXY_URL.to_string());

    let url = reqwest::Url::parse(&raw).ok()?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    Some(url.as_str().trim_end_matches('/').to_string())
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
        assert_eq!(result.identity.api_access_mode, "proxy");
        assert_eq!(result.identity.in_active_game, Some(false));
        assert!(resolve_riot_proxy_url().is_some_and(|u| u.starts_with("https://")));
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
        let payload = client
            .fetch_match_history("tducn#2111", "vn2", None, &[], 10)
            .unwrap();
        let request = server.join().unwrap();
        assert!(
            request
                .starts_with("GET /v1/matches?riotId=tducn%232111&region=vn2&count=10&exclude= ")
        );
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
        assert_eq!(
            percent_encode_path_segment("Đấu Sĩ"),
            "%C4%90%E1%BA%A5u%20S%C4%A9"
        );
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"riot:secret123"), "cmlvdDpzZWNyZXQxMjM=");
    }

    #[test]
    fn parses_lcu_lockfile_and_current_summoner() {
        let lock =
            parse_lockfile("LeagueClient:12345:54321:abcDEF_99:https\r\n").expect("valid lockfile");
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
        assert_eq!(
            (puuid.as_str(), game.as_str(), tag.as_str()),
            ("p-tducn-001", "tducn", "2111")
        );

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

        assert!(
            parse_tft_league_v1_json(&serde_json::json!([]))
                .unwrap()
                .is_none()
        );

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
        assert!(
            winner.augments.is_empty(),
            "augments: null must parse as empty Vec"
        );
        assert_eq!(winner.traits[0].name, "DA_KDA19");
        assert_eq!(winner.units[0].character_id, "DA_19_Ahri");
        assert_eq!(winner.units[0].item_names.len(), 2);

        let fourth = &rec.participants[1];
        assert_eq!(fourth.placement, 4);
        assert_eq!(fourth.riot_id, "RivalVN#VN2");
        assert!(!fourth.win);
        assert!(
            fourth.augments.is_empty(),
            "missing augments must parse as empty Vec"
        );
    }
}
