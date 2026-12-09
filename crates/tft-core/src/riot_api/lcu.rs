use super::*;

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
        let auth = format!(
            "Basic {}",
            base64_encode(format!("riot:{}", lock.password).as_bytes())
        );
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
