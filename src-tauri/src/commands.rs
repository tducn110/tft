use super::*;

#[tauri::command]
pub(crate) fn get_snapshot(state: State<'_, AppState>) -> OverlaySnapshot {
    state.build_snapshot()
}

#[tauri::command]
pub(crate) fn get_catalog_summary(state: State<'_, AppState>) -> CatalogSummary {
    state.catalog_summary()
}

#[tauri::command]
pub(crate) fn custom_team_code(
    state: State<'_, AppState>,
    set_number: u8,
    units: Vec<String>,
) -> Result<String, String> {
    state
        .catalog
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .custom_team_code(set_number, &units)
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub(crate) fn pin_comp(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: Option<String>,
) -> Result<OverlaySnapshot, String> {
    if let Some(ref slug) = slug {
        if state
            .catalog
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .find_comp(slug)
            .is_none()
        {
            return Err("Đội hình không còn tồn tại trong dữ liệu hiện tại".into());
        }
    }
    *state.pinned_slug.lock().unwrap_or_else(|e| e.into_inner()) = slug;
    Ok(publish_snapshot(&app, &state))
}

#[tauri::command]
pub(crate) fn scan_augments_now(app: AppHandle, state: State<'_, AppState>) -> OverlaySnapshot {
    state.force_augment_scan.store(true, Ordering::Relaxed);
    state.poll_wake.notify_one();
    publish_snapshot(&app, &state)
}

#[tauri::command]
pub(crate) fn set_click_through(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, String> {
    apply_click_through(&app, &state, enabled)
}

#[tauri::command]
pub(crate) fn hide_overlay(app: AppHandle) -> Result<(), String> {
    hide_overlay_windows(&app)
}

#[tauri::command]
pub(crate) fn set_overlay_collapsed(app: AppHandle, collapsed: bool) -> Result<(), String> {
    let win = app
        .get_webview_window("overlay")
        .ok_or_else(|| "Overlay window not found".to_string())?;
    let scale = win.scale_factor().unwrap_or(1.0);
    let cur_w = win
        .inner_size()
        .map(|s| (s.width as f64 / scale).max(340.0))
        .unwrap_or(400.0);
    let target_h = if collapsed { 56.0 } else { 680.0 };
    win.set_size(LogicalSize::new(cur_w, target_h))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn set_debug_boxes(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> bool {
    state.debug_boxes.store(enabled, Ordering::Relaxed);
    let _ = publish_snapshot(&app, &state);
    enabled
}

#[tauri::command]
pub(crate) fn set_board_guide(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> bool {
    state.board_guide.store(enabled, Ordering::Relaxed);
    let _ = publish_snapshot(&app, &state);
    enabled
}

#[tauri::command]
pub(crate) async fn sync_dataset(app: AppHandle) -> Result<CatalogSummary, String> {
    let guard = Arc::clone(&app.state::<AppState>().sync_lock)
        .try_lock_owned()
        .map_err(|_| "Đang đồng bộ dữ liệu, hãy chờ hoàn tất".to_string())?;
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        let state = app.state::<AppState>();
        let existing = state
            .catalog
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .dataset
            .clone();
        let updated = sync_latest_dataset(&existing).map_err(|e| e.to_string())?;
        save_json_atomic(&data_dir().join("dataset_vi.json"), &updated)
            .map_err(|e| e.to_string())?;
        {
            let mut catalog = state.catalog.write().unwrap_or_else(|e| e.into_inner());
            let mut pinned = state.pinned_slug.lock().unwrap_or_else(|e| e.into_inner());
            let updated = TftCatalog::from_dataset(updated);
            if pinned
                .as_deref()
                .is_some_and(|slug| updated.find_comp(slug).is_none())
            {
                *pinned = None;
            }
            *catalog = updated;
        }
        let _ = publish_snapshot(&app, &state);
        Ok(state.catalog_summary())
    })
    .await
    .map_err(|e| e.to_string())?
}
