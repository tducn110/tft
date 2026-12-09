use super::*;

impl AppState {
    pub(crate) fn has_riot_api_access(&self) -> bool {
        self.riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .has_riot_api_access()
    }

    pub(crate) fn refresh_lcu_player(&self) {
        let detected = detect_lcu_player();
        *self.lcu_player.lock().unwrap_or_else(|e| e.into_inner()) = detected;
    }

    pub(crate) fn sync_riot_player_blocking(&self) -> Result<(), String> {
        self.refresh_lcu_player();
        let cfg = self
            .riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if !cfg.has_riot_api_access() {
            let msg = "Chưa cấu hình Riot API Key hoặc Riot Proxy. Hãy nhập key hoặc đặt TFT_RIOT_PROXY_URL để đồng bộ hạng & trạng thái trận."
                .to_string();
            *self
                .riot_status_message
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
            return Err(msg);
        }
        let api_key = cfg.effective_api_key();
        let Some(client) = self.riot_api.as_ref() else {
            let msg = "Không thể khởi tạo Riot API HTTP client".to_string();
            *self
                .riot_status_message
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
            return Err(msg);
        };
        match client.sync_player(&cfg.riot_id, &cfg.region, api_key.as_deref()) {
            Ok(result) => {
                let note = result.identity.status_message.clone();
                *self.riot_synced.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
                *self
                    .riot_status_message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = note;
                Ok(())
            }
            Err(err) => {
                let msg = err.to_string();
                *self
                    .riot_status_message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
                Err(msg)
            }
        }
    }

    pub(crate) fn current_match_history(&self) -> MatchHistoryPayload {
        let cfg = self
            .riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(cached) = self
            .match_history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            if cached.riot_id.eq_ignore_ascii_case(&cfg.riot_id)
                && cached.region.eq_ignore_ascii_case(&cfg.region)
            {
                return cached.clone();
            }
        }
        MatchHistoryPayload::empty(cfg.riot_id, cfg.region)
    }

    pub(crate) fn refresh_match_history_blocking(
        &self,
        count: u8,
    ) -> Result<MatchHistoryPayload, String> {
        let cfg = self
            .riot_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if !cfg.has_riot_api_access() {
            return Err(
                "Chưa cấu hình Riot API Key hoặc Riot Proxy. Hãy nhập key hoặc đặt TFT_RIOT_PROXY_URL để tải lịch sử trận TFT."
                    .to_string(),
            );
        }
        let api_key = cfg.effective_api_key();
        let Some(client) = self.riot_api.as_ref() else {
            return Err("Không thể khởi tạo Riot API HTTP client".to_string());
        };
        let cached_matches = self
            .match_history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .filter(|c| {
                c.riot_id.eq_ignore_ascii_case(&cfg.riot_id)
                    && c.region.eq_ignore_ascii_case(&cfg.region)
            })
            .map(|c| c.matches.clone())
            .unwrap_or_default();

        let payload = client
            .fetch_match_history(
                &cfg.riot_id,
                &cfg.region,
                api_key.as_deref(),
                &cached_matches,
                count,
            )
            .map_err(|e| e.to_string())?;
        save_json_atomic(&match_history_cache_path(), &payload).map_err(|e| e.to_string())?;
        *self.match_history.lock().unwrap_or_else(|e| e.into_inner()) = Some(payload.clone());
        Ok(payload)
    }
}

#[tauri::command]
pub(crate) fn set_riot_player(
    app: AppHandle,
    state: State<'_, AppState>,
    riot_id: String,
    region: Option<String>,
    api_key: Option<String>,
    clear_api_key: Option<bool>,
) -> Result<OverlaySnapshot, String> {
    let trimmed_id = riot_id.trim();
    let canonical_id = if trimmed_id.is_empty() {
        DEFAULT_RIOT_ID.to_string()
    } else {
        let (game, tag) = parse_riot_id(trimmed_id).ok_or_else(|| {
            "Riot ID không hợp lệ. Vui lòng nhập dạng Ten#Tag (ví dụ: tducn#2111).".to_string()
        })?;
        format!("{game}#{tag}")
    };

    let mut cfg = state
        .riot_config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let new_region = match region.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(r) => normalize_platform(r).map_err(|e| e.to_string())?,
        None => cfg.region.clone(),
    };

    let identity_changed = !cfg.riot_id.eq_ignore_ascii_case(&canonical_id)
        || !cfg.region.eq_ignore_ascii_case(&new_region);
    cfg.riot_id = canonical_id;
    cfg.region = new_region;
    if clear_api_key == Some(true) {
        cfg.api_key = None;
    } else if let Some(key) = api_key {
        let trimmed_key = key.trim();
        if !trimmed_key.is_empty() {
            cfg.api_key = Some(trimmed_key.to_string());
        }
    }

    save_json_atomic(&riot_player_config_path(), &cfg).map_err(|e| e.to_string())?;
    let status_note = if clear_api_key == Some(true) {
        "Đã xóa API Key cá nhân — quay lại dùng Riot Proxy mặc định".to_string()
    } else {
        "Đã lưu cấu hình Riot ID".to_string()
    };
    *state.riot_config.lock().unwrap_or_else(|e| e.into_inner()) = cfg;
    if identity_changed {
        *state.riot_synced.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *state
            .match_history
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
    }
    *state
        .riot_status_message
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(status_note);

    Ok(publish_snapshot(&app, &state))
}

#[tauri::command]
pub(crate) async fn sync_riot_player(app: AppHandle) -> Result<OverlaySnapshot, String> {
    let guard = Arc::clone(&app.state::<AppState>().riot_sync_lock)
        .try_lock_owned()
        .map_err(|_| "Đang đồng bộ Riot API, vui lòng chờ hoàn tất".to_string())?;
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        let state = app.state::<AppState>();
        let sync_res = state.sync_riot_player_blocking();
        let snap = publish_snapshot(&app, &state);
        sync_res.map(|()| snap)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) fn get_match_history(state: State<'_, AppState>) -> MatchHistoryPayload {
    state.current_match_history()
}

#[tauri::command]
pub(crate) async fn refresh_match_history(
    app: AppHandle,
    count: Option<u8>,
) -> Result<MatchHistoryPayload, String> {
    let guard = Arc::clone(&app.state::<AppState>().match_sync_lock)
        .try_lock_owned()
        .map_err(|_| "Đang tải lịch sử trận từ Riot API, vui lòng chờ hoàn tất".to_string())?;
    let limit = count.unwrap_or(10);
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        app.state::<AppState>()
            .refresh_match_history_blocking(limit)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn spawn_initial_riot_sync(app: AppHandle) {
    if !app.state::<AppState>().has_riot_api_access() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let sync_app = app.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let state = sync_app.state::<AppState>();
            let _ = state.sync_riot_player_blocking();
            let _ = publish_snapshot(&sync_app, &state);
            if state.current_match_history().matches.is_empty() {
                let _ = state.refresh_match_history_blocking(10);
            }
        })
        .await;
    });
}
