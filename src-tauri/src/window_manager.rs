use crate::riot_state::data_dir;
use crate::{publish_snapshot, win_overlay, AppState};
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tft_core::OverlaySnapshot;

pub fn log_window_error(context: &str, err: impl std::fmt::Display) {
    use std::io::Write;
    eprintln!("{context}: {err}");
    let dir = data_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("overlay-runtime.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let _ = writeln!(file, "{now} {context}: {err}");
    }
}

pub fn exclude_app_windows_from_capture(app: &AppHandle) -> bool {
    #[cfg(target_os = "windows")]
    {
        let mut all_ok = true;
        for label in ["overlay", "hud"] {
            if let Some(win) = app.get_webview_window(label) {
                match win.hwnd() {
                    Ok(hwnd) => {
                        if !win_overlay::exclude_window_from_capture(hwnd.0) {
                            log_window_error(
                                &format!("{label} WDA_EXCLUDEFROMCAPTURE"),
                                "SetWindowDisplayAffinity returned false",
                            );
                            all_ok = false;
                        }
                    }
                    Err(err) => {
                        log_window_error(&format!("{label} hwnd"), err);
                        all_ok = false;
                    }
                }
            }
        }
        all_ok
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        false
    }
}

pub fn configure_spatial_hud(app: &AppHandle) {
    let excluded = exclude_app_windows_from_capture(app);
    app.state::<AppState>()
        .capture_excluded
        .store(excluded, Ordering::Relaxed);
    if let Some(hud) = app.get_webview_window("hud") {
        if let Err(err) = hud.set_ignore_cursor_events(true) {
            log_window_error("HUD click-through setup", err);
        }
        #[cfg(target_os = "windows")]
        if let Ok(hwnd) = hud.hwnd() {
            win_overlay::apply_win32_noactivate_clickthrough(hwnd.0);
        }
    }
}

pub fn sync_spatial_hud(
    app: &AppHandle,
    snap: &OverlaySnapshot,
    win_rect: Option<win_overlay::TftWindowRect>,
) {
    let Some(hud) = app.get_webview_window("hud") else {
        return;
    };
    let state = app.state::<AppState>();
    let overlays_enabled = !state.overlays_hidden.load(Ordering::Relaxed);
    let has_items = win_rect.is_some()
        || snap.debug_boxes
        || !snap.state.augments.is_empty()
        || snap.state.shop.iter().any(|s| s.should_buy)
        || (snap.board_guide
            && snap.pinned_comp.is_some()
            && snap.state.augments.is_empty()
            && snap
                .state
                .board
                .positioning
                .as_ref()
                .is_some_and(|p| !p.markers.is_empty()));
    let foreground_ok = win_rect.is_some_and(|rect| {
        if snap.debug_boxes || state.capture_excluded.load(Ordering::Relaxed) {
            win_overlay::is_tft_or_self_foreground(rect)
        } else {
            win_overlay::is_tft_foreground(rect)
        }
    });

    if !win_overlay::should_show_spatial_hud(
        snap.state.source,
        overlays_enabled,
        foreground_ok,
        has_items,
    ) {
        if hud.is_visible().unwrap_or(true) {
            if let Err(err) = hud.hide() {
                log_window_error("HUD hide", err);
            }
        }
        return;
    }

    if let Some((x, y, w, h)) = win_rect.and_then(|r| r.hud_bounds()) {
        let pos = PhysicalPosition::new(x, y);
        let size = PhysicalSize::new(w, h);
        if hud.outer_position().ok() != Some(pos) {
            if let Err(err) = hud.set_position(pos) {
                log_window_error("HUD position", err);
                return;
            }
        }
        if hud.inner_size().ok() != Some(size) {
            if let Err(err) = hud.set_size(size) {
                log_window_error("HUD size", err);
                return;
            }
        }
    }

    if let Err(err) = hud.set_ignore_cursor_events(true) {
        log_window_error("HUD click-through", err);
        return;
    }
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = hud.hwnd() {
        win_overlay::apply_win32_noactivate_clickthrough(hwnd.0);
        let _ = win_overlay::exclude_window_from_capture(hwnd.0);
    }
    if !hud.is_visible().unwrap_or(false) {
        if state.overlays_hidden.load(Ordering::Relaxed) {
            return;
        }
        if let Err(err) = hud.show() {
            log_window_error("HUD show", err);
        }
    }
}

pub fn apply_click_through(
    app: &AppHandle,
    state: &AppState,
    enabled: bool,
) -> Result<bool, String> {
    let window = app
        .get_webview_window("overlay")
        .ok_or_else(|| "Overlay window not found".to_string())?;
    window
        .set_always_on_top(enabled)
        .map_err(|e| e.to_string())?;
    window
        .set_ignore_cursor_events(enabled)
        .map_err(|e| e.to_string())?;
    state.click_through.store(enabled, Ordering::Relaxed);
    let _ = publish_snapshot(app, state);
    Ok(enabled)
}

pub fn hide_overlay_windows(app: &AppHandle) -> Result<(), String> {
    app.state::<AppState>()
        .overlays_hidden
        .store(true, Ordering::Relaxed);
    let mut errors = Vec::new();
    for label in ["overlay", "hud"] {
        if let Some(window) = app.get_webview_window(label) {
            if let Err(err) = window.hide() {
                log_window_error(&format!("Hide {label}"), &err);
                errors.push(format!("{label}: {err}"));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

pub fn toggle_overlay_visibility(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.overlays_hidden.load(Ordering::Relaxed) {
        let _ = hide_overlay_windows(app);
    } else if let Some(win) = app.get_webview_window("overlay") {
        match win.show() {
            Ok(()) => {
                state.overlays_hidden.store(false, Ordering::Relaxed);
                let excluded = exclude_app_windows_from_capture(app);
                state.capture_excluded.store(excluded, Ordering::Relaxed);
                sync_spatial_hud(
                    app,
                    &state.build_snapshot(),
                    win_overlay::find_tft_client_rect(),
                );
            }
            Err(err) => log_window_error("Dock show", err),
        }
    }
}

pub fn setup_tray_and_shortcuts(app: &AppHandle) -> anyhow::Result<()> {
    let toggle_vis = MenuItem::with_id(
        app,
        "toggle_vis",
        "Ẩn / Hiện Overlay (Ctrl+Shift+T)",
        true,
        None::<&str>,
    )?;
    let scan_augments = MenuItem::with_id(
        app,
        "scan_augments",
        "Quét 3 Lõi ngay (F8)",
        true,
        None::<&str>,
    )?;
    let toggle_lock = MenuItem::with_id(
        app,
        "toggle_lock",
        "Bật / Tắt Xuyên Chuột (F9)",
        true,
        None::<&str>,
    )?;
    let reset_pos = MenuItem::with_id(
        app,
        "reset_pos",
        "Đặt lại vị trí Overlay",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&toggle_vis, &scan_augments, &toggle_lock, &reset_pos, &quit],
    )?;

    let mut tray_builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("TFT Overlay VN (F8: Quét Lõi | F9: Khóa chuột | Ctrl+Shift+T: Ẩn/Hiện)")
        .on_menu_event(|app, event| {
            let state = app.state::<AppState>();
            match event.id.as_ref() {
                "toggle_vis" => toggle_overlay_visibility(app),
                "scan_augments" => {
                    state.force_augment_scan.store(true, Ordering::Relaxed);
                    state.poll_wake.notify_one();
                }
                "toggle_lock" => {
                    let cur = state.click_through.load(Ordering::Relaxed);
                    if let Err(err) = apply_click_through(app, &state, !cur) {
                        log_window_error("Tray click-through", err);
                    }
                }
                "reset_pos" => {
                    if let Some(win) = app.get_webview_window("overlay") {
                        if let Err(err) = win.center() {
                            log_window_error("Dock reset position", err);
                        }
                        if let Err(err) = win.show() {
                            log_window_error("Dock reset show", err);
                        } else {
                            state.overlays_hidden.store(false, Ordering::Relaxed);
                            let excluded = exclude_app_windows_from_capture(app);
                            state.capture_excluded.store(excluded, Ordering::Relaxed);
                            sync_spatial_hud(
                                app,
                                &state.build_snapshot(),
                                win_overlay::find_tft_client_rect(),
                            );
                        }
                    }
                }
                "quit" => app.exit(0),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_overlay_visibility(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    }
    tray_builder.build(app)?;

    let f8 = Shortcut::new(None, Code::F8);
    let f9 = Shortcut::new(None, Code::F9);
    let ctrl_shift_t = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyT);

    if let Err(err) = app
        .global_shortcut()
        .on_shortcut(f8, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let state = app.state::<AppState>();
                state.force_augment_scan.store(true, Ordering::Relaxed);
                state.poll_wake.notify_one();
            }
        })
    {
        log_window_error("Register F8 hotkey", err);
    }

    if let Err(err) = app
        .global_shortcut()
        .on_shortcut(f9, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let state = app.state::<AppState>();
                let cur = state.click_through.load(Ordering::Relaxed);
                if let Err(err) = apply_click_through(app, &state, !cur) {
                    log_window_error("F9 click-through", err);
                }
            }
        })
    {
        log_window_error("Register F9 hotkey", err);
    }

    if let Err(err) = app
        .global_shortcut()
        .on_shortcut(ctrl_shift_t, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                toggle_overlay_visibility(app);
            }
        })
    {
        log_window_error("Register Ctrl+Shift+T hotkey", err);
    }

    Ok(())
}
