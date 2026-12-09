use super::*;

mod proxy;

fn describe_riot_http_error(status: StatusCode, context: &str) -> anyhow::Error {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => anyhow::anyhow!(
            "Riot API Key không hợp lệ hoặc đã hết hạn (HTTP {}). Hãy tạo key mới tại developer.riotgames.com.",
            status.as_u16()
        ),
        StatusCode::NOT_FOUND => anyhow::anyhow!("{context} (HTTP 404)."),
        StatusCode::TOO_MANY_REQUESTS => {
            anyhow::anyhow!(
                "Riot API đang giới hạn tốc độ (HTTP 429). Vui lòng thử lại sau ít giây."
            )
        }
        other => anyhow::anyhow!("{context} (HTTP {}).", other.as_u16()),
    }
}

/// Official Riot Games REST API client (Account-v1, TFT-League-v1, Spectator-TFT-v5).
pub struct RiotApiClient {
    pub(super) client: reqwest::blocking::Client,
    pub(super) proxy_url: Option<String>,
}

impl RiotApiClient {
    pub fn new() -> anyhow::Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(6))
            .connect_timeout(Duration::from_secs(3))
            .user_agent("tft-overlay-vn/0.3")
            .build()?;
        let proxy_url = resolve_riot_proxy_url();
        Ok(Self { client, proxy_url })
    }

    pub fn has_proxy(&self) -> bool {
        self.proxy_url.is_some()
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
        if self.proxy_url.is_some()
            && api_key
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .is_none()
        {
            return self.sync_player_via_proxy(riot_id, &platform);
        }
        let api_key = api_key.map(str::trim).filter(|key| !key.is_empty()).ok_or_else(|| {
            anyhow::anyhow!("Chưa cấu hình Riot API Key hoặc Riot Proxy. Hãy nhập key hoặc đặt TFT_RIOT_PROXY_URL.")
        })?;
        let regional = regional_host_for_platform(&platform);

        // 1. Account-v1: resolve Riot ID -> puuid + canonical casing.
        let (puuid, canon_game, canon_tag) =
            self.fetch_account_v1(&game_name, &tag_line, regional, api_key)?;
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

        Ok(Self::build_sync_result(
            canon_game,
            canon_tag,
            platform,
            puuid,
            league_entry,
            in_active_game,
            active_game_id,
            lobby_players,
            spectator_note,
            "personal_key",
        ))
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
        if self.proxy_url.is_some()
            && api_key
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .is_none()
        {
            return self.fetch_match_history_via_proxy(riot_id, &platform, cached_matches, count);
        }
        let api_key = api_key.map(str::trim).filter(|key| !key.is_empty()).ok_or_else(|| {
            anyhow::anyhow!("Chưa cấu hình Riot API Key hoặc Riot Proxy. Hãy nhập key hoặc đặt TFT_RIOT_PROXY_URL.")
        })?;
        let account_regional = regional_host_for_platform(&platform);
        let match_regional = match_regional_host_for_platform(&platform);
        let limit = count.clamp(1, 15);

        // 1. Account-v1: resolve Riot ID -> puuid.
        let (puuid, canon_game, canon_tag) =
            self.fetch_account_v1(&game_name, &tag_line, account_regional, api_key)?;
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
