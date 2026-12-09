use super::*;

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
                hp: None,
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

    participants.sort_by_key(|p| {
        if p.placement == 0 {
            u8::MAX
        } else {
            p.placement
        }
    });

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
