use super::*;

impl RiotApiClient {
    pub(super) fn proxy_json(
        &self,
        path: &str,
        riot_id: &str,
        platform: &str,
        extra: &[(&str, String)],
    ) -> anyhow::Result<Value> {
        let base = self
            .proxy_url
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("Riot Proxy chưa cấu hình"))?;
        let mut request = self
            .client
            .get(format!("{base}{path}"))
            .query(&[("riotId", riot_id), ("region", platform)]);
        for (key, value) in extra {
            request = request.query(&[(key, value)]);
        }
        let response = request
            .send()
            .map_err(|e| anyhow::anyhow!("Không thể kết nối Riot Proxy: {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.json::<Value>().unwrap_or(Value::Null);
            let message = body
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Riot Proxy trả về lỗi");
            return Err(match status {
                StatusCode::TOO_MANY_REQUESTS => anyhow::anyhow!(
                    "Riot Proxy đang giới hạn lưu lượng (429). Vui lòng thử lại sau ít giây."
                ),
                StatusCode::NOT_FOUND => anyhow::anyhow!("Không tìm thấy Riot ID trên Riot API."),
                _ => anyhow::anyhow!("{message} (Riot Proxy HTTP {})", status.as_u16()),
            });
        }
        response
            .json()
            .map_err(|e| anyhow::anyhow!("Lỗi đọc dữ liệu Riot Proxy: {e}"))
    }

    pub(super) fn fetch_account_v1(
        &self,
        game_name: &str,
        tag_line: &str,
        regional: &str,
        api_key: &str,
    ) -> anyhow::Result<(String, String, String)> {
        let account_url = format!(
            "https://{regional}.api.riotgames.com/riot/account/v1/accounts/by-riot-id/{}/{}",
            percent_encode_path_segment(game_name),
            percent_encode_path_segment(tag_line),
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
        parse_account_v1_json(&account_json)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_sync_result(
        canon_game: String,
        canon_tag: String,
        platform: String,
        puuid: String,
        league_entry: Option<TftLeagueEntry>,
        in_active_game: Option<bool>,
        active_game_id: Option<u64>,
        lobby_players: Vec<LobbyPlayer>,
        spectator_note: Option<String>,
        access_mode: &str,
    ) -> RiotApiSyncResult {
        let prefix = if access_mode == "proxy" {
            "Đã đồng bộ qua Riot Proxy"
        } else {
            "Đã đồng bộ Riot API"
        };
        let status_message = if let Some(note) = spectator_note {
            Some(format!("{prefix} · {note}"))
        } else if in_active_game == Some(true) {
            Some(format!(
                "{prefix} · Đang trong trận ({} người chơi)",
                lobby_players.len()
            ))
        } else if league_entry.is_some() {
            Some(format!("{prefix} · Hiện không trong trận"))
        } else {
            Some(format!("{prefix} · Chưa có hạng TFT mùa này"))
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
        RiotApiSyncResult {
            identity: PlayerIdentity {
                riot_id: format!("{canon_game}#{canon_tag}"),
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
                api_access_mode: access_mode.to_string(),
                status_message,
            },
            lobby_players,
        }
    }

    pub(super) fn sync_player_via_proxy(
        &self,
        riot_id: &str,
        platform: &str,
    ) -> anyhow::Result<RiotApiSyncResult> {
        let data = self.proxy_json("/v1/player", riot_id, platform, &[])?;
        let account = data
            .get("account")
            .ok_or_else(|| anyhow::anyhow!("Riot Proxy thiếu dữ liệu account"))?;
        let (puuid, canon_game, canon_tag) = parse_account_v1_json(account)?;
        let canon_riot_id = format!("{canon_game}#{canon_tag}");
        let league = data
            .get("league")
            .cloned()
            .unwrap_or(Value::Array(Vec::new()));
        let league_entry = parse_tft_league_v1_json(&league)?;
        let spectator_status = data
            .get("spectatorStatus")
            .and_then(Value::as_u64)
            .unwrap_or(502);
        let mut in_active_game = None;
        let mut active_game_id = None;
        let mut lobby_players = Vec::new();
        let spectator_note = match spectator_status {
            200 => {
                if let Some(spectator) = data.get("spectator") {
                    if let Ok((gid, players)) =
                        parse_spectator_tft_v5_json(spectator, &puuid, &canon_riot_id)
                    {
                        in_active_game = Some(true);
                        active_game_id = Some(gid);
                        lobby_players = players;
                    }
                }
                None
            }
            404 => {
                in_active_game = Some(false);
                None
            }
            403 => Some("API key phía Riot Proxy không có quyền spectator-tft-v5".to_string()),
            429 => Some("Spectator API tạm giới hạn tốc độ (429)".to_string()),
            status => Some(format!("Spectator API HTTP {status}")),
        };
        Ok(Self::build_sync_result(
            canon_game,
            canon_tag,
            platform.to_string(),
            puuid,
            league_entry,
            in_active_game,
            active_game_id,
            lobby_players,
            spectator_note,
            "proxy",
        ))
    }

    pub(super) fn fetch_match_history_via_proxy(
        &self,
        riot_id: &str,
        platform: &str,
        cached_matches: &[MatchRecord],
        count: u8,
    ) -> anyhow::Result<MatchHistoryPayload> {
        let cached_by_id: HashMap<&str, &MatchRecord> = cached_matches
            .iter()
            .map(|m| (m.match_id.as_str(), m))
            .collect();
        let exclude = cached_by_id.keys().copied().collect::<Vec<_>>().join(",");
        let extra = [
            ("count", count.clamp(1, 10).to_string()),
            ("exclude", exclude),
        ];
        let data = self.proxy_json("/v1/matches", riot_id, platform, &extra)?;
        let match_ids = data
            .get("matchIds")
            .and_then(Value::as_array)
            .ok_or_else(|| anyhow::anyhow!("Riot Proxy thiếu danh sách trận"))?;
        let raw_matches = data
            .get("matches")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let raw_by_id: HashMap<String, Value> = raw_matches
            .into_iter()
            .filter_map(|entry| {
                Some((
                    entry.get("matchId")?.as_str()?.to_string(),
                    entry.get("raw")?.clone(),
                ))
            })
            .collect();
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
        let rate_limited = data
            .get("rateLimited")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let status_message = Some(if rate_limited {
            format!(
                "Đã tải {} trận TFT qua Riot Proxy (tạm dừng do Riot API giới hạn tốc độ 429)",
                matches.len()
            )
        } else if matches.is_empty() {
            "Chưa có trận TFT gần đây trên Riot API".to_string()
        } else {
            format!(
                "Đã đồng bộ {} trận TFT qua Riot Proxy ({} mới tải)",
                matches.len(),
                newly_fetched
            )
        });
        Ok(MatchHistoryPayload {
            riot_id: data
                .get("riotId")
                .and_then(Value::as_str)
                .unwrap_or(riot_id)
                .to_string(),
            region: platform.to_string(),
            puuid: data
                .get("puuid")
                .and_then(Value::as_str)
                .map(str::to_string),
            matches,
            last_synced_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()
                .map(|d| d.as_millis() as u64),
            status_message,
        })
    }
}
