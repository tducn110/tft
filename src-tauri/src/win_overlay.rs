use image::RgbaImage;
use tft_core::DataSourceMode;

#[derive(Debug, Clone, Copy)]
pub struct TftWindowRect {
    #[cfg(target_os = "windows")]
    pub hwnd: windows::Win32::Foundation::HWND,
    pub standalone: bool,
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

impl TftWindowRect {
    /// Physical `(left, top, width, height)` bounds for the full-client `hud` spatial canvas.
    pub fn hud_bounds(&self) -> Option<(i32, i32, u32, u32)> {
        self.buffer_len().ok()?;
        let _right = self.left.checked_add(i32::try_from(self.width).ok()?)?;
        let _bottom = self.top.checked_add(i32::try_from(self.height).ok()?)?;
        Some((self.left, self.top, self.width, self.height))
    }

    fn buffer_len(&self) -> anyhow::Result<usize> {
        let pixels = (self.width as usize)
            .checked_mul(self.height as usize)
            .ok_or_else(|| anyhow::anyhow!("Capture dimensions overflow"))?;
        anyhow::ensure!(
            self.width > 0
                && self.height > 0
                && self.width <= 16384
                && self.height <= 16384
                && pixels <= 64 * 1024 * 1024,
            "Unsupported capture dimensions"
        );
        pixels
            .checked_mul(4)
            .ok_or_else(|| anyhow::anyhow!("Capture buffer overflow"))
    }
}

/// Decide whether the full-client spatial `hud` window should be visible.
pub fn should_show_spatial_hud(
    mode: DataSourceMode,
    overlays_enabled: bool,
    foreground_ok: bool,
    has_spatial_items: bool,
) -> bool {
    if !overlays_enabled || !has_spatial_items {
        return false;
    }
    match mode {
        DataSourceMode::Mock => true,
        DataSourceMode::Live => foreground_ok,
    }
}

/// Read passive cursor position normalized into `[0.0, 1.0]` inside the TFT client rect.
/// Pure Win32 `GetCursorPos` (read-only, never injects or hooks into game processes).
#[cfg(target_os = "windows")]
pub fn cursor_in_client(rect: TftWindowRect) -> Option<(f32, f32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    if rect.width == 0 || rect.height == 0 {
        return None;
    }
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt).ok()?;
    }
    let rx = (pt.x - rect.left) as f32 / rect.width as f32;
    let ry = (pt.y - rect.top) as f32 / rect.height as f32;
    if (0.0..=1.0).contains(&rx) && (0.0..=1.0).contains(&ry) {
        Some((rx, ry))
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
pub fn cursor_in_client(_rect: TftWindowRect) -> Option<(f32, f32)> {
    None
}

#[cfg(target_os = "windows")]
pub fn is_tft_foreground(rect: TftWindowRect) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    unsafe { GetForegroundWindow() == rect.hwnd }
}

#[cfg(not(target_os = "windows"))]
pub fn is_tft_foreground(_rect: TftWindowRect) -> bool {
    false
}

#[cfg(target_os = "windows")]
pub fn is_tft_or_self_foreground(rect: TftWindowRect) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let foreground = GetForegroundWindow();
        let mut foreground_pid = 0;
        GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
        foreground == rect.hwnd || foreground_pid == std::process::id()
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_tft_or_self_foreground(_rect: TftWindowRect) -> bool {
    false
}

/// Exclude an overlay/HUD window from Win32 BitBlt/DWM screen capture (`WDA_EXCLUDEFROMCAPTURE`,
/// Windows 10 2004+) so our own windows never occlude OCR/CV pixels while staying visible on screen.
#[cfg(target_os = "windows")]
pub fn exclude_window_from_capture(raw_hwnd: *mut std::ffi::c_void) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    };
    unsafe { SetWindowDisplayAffinity(HWND(raw_hwnd), WDA_EXCLUDEFROMCAPTURE).is_ok() }
}

#[cfg(target_os = "windows")]
pub fn apply_win32_noactivate_clickthrough(raw_hwnd: *mut std::ffi::c_void) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_NOACTIVATE,
        WS_EX_TRANSPARENT,
    };
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        // Preserve Tauri/WebView2's layered alpha setup; enforce click-through, no-activate, and TOPMOST Z-order.
        let flags = (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as isize;
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, current | flags);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(any(windows, test))]
fn is_standalone_game_exe(name: &str) -> bool {
    name.eq_ignore_ascii_case("TFTClient-Win64-Shipping.exe")
}

/// Return true only when a game client rect fills its monitor (Fullscreen / Borderless Fullscreen),
/// allowing +/-4px DPI rounding tolerance while rejecting windowed clients.
#[cfg(any(windows, test))]
pub fn is_fullscreen_rect(win_w: u32, win_h: u32, mon_w: u32, mon_h: u32) -> bool {
    mon_w >= 640 && mon_h >= 480 && win_w.abs_diff(mon_w) <= 4 && win_h.abs_diff(mon_h) <= 4
}

#[cfg(windows)]
pub fn find_tft_client_rect() -> Option<TftWindowRect> {
    use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    };

    struct SearchState {
        standalone_pids: Vec<u32>,
        foreground: HWND,
        best: Option<(u8, TftWindowRect)>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // EnumWindows calls this synchronously with our SearchState pointer.
        unsafe {
            let state = &mut *(lparam.0 as *mut SearchState);
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let standalone = state.standalone_pids.contains(&pid);
            if !standalone {
                let len = GetWindowTextLengthW(hwnd);
                if len <= 0 {
                    return BOOL(1);
                }
                let mut buf = vec![0; len as usize + 1];
                let copied = GetWindowTextW(hwnd, &mut buf);
                let title =
                    String::from_utf16_lossy(&buf[..copied.max(0) as usize]).to_ascii_lowercase();
                if !title.contains("league of legends (tm) client") || title.contains("tft overlay")
                {
                    return BOOL(1);
                }
            }
            let mut rect = RECT::default();
            if GetClientRect(hwnd, &mut rect).is_err() {
                return BOOL(1);
            }
            let width = (rect.right - rect.left).max(0) as u32;
            let height = (rect.bottom - rect.top).max(0) as u32;
            if width < 640 || height < 480 {
                return BOOL(1);
            }
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if hmon.is_invalid() {
                return BOOL(1);
            }
            let mut mon_info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(hmon, &mut mon_info).as_bool() {
                return BOOL(1);
            }
            let mon_w = (mon_info.rcMonitor.right - mon_info.rcMonitor.left).max(0) as u32;
            let mon_h = (mon_info.rcMonitor.bottom - mon_info.rcMonitor.top).max(0) as u32;
            if !is_fullscreen_rect(width, height, mon_w, mon_h) {
                return BOOL(1);
            }
            let mut point = POINT {
                x: rect.left,
                y: rect.top,
            };
            if !ClientToScreen(hwnd, &mut point).as_bool() {
                return BOOL(1);
            }

            let rank = 2 * u8::from(standalone) + u8::from(hwnd == state.foreground);
            if state.best.as_ref().is_none_or(|(best, _)| rank > *best) {
                state.best = Some((
                    rank,
                    TftWindowRect {
                        hwnd,
                        standalone,
                        left: point.x,
                        top: point.y,
                        width,
                        height,
                    },
                ));
            }
            BOOL(1)
        }
    }

    let mut standalone_pids = Vec::new();
    unsafe {
        // A process list is enough to identify TFT without opening the game process.
        if let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut next = Process32FirstW(snapshot, &mut entry);
            while next.is_ok() {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&unit| unit == 0)
                    .unwrap_or(entry.szExeFile.len());
                if is_standalone_game_exe(&String::from_utf16_lossy(&entry.szExeFile[..len])) {
                    standalone_pids.push(entry.th32ProcessID);
                }
                next = Process32NextW(snapshot, &mut entry);
            }
            let _ = CloseHandle(snapshot);
        }
        let mut state = SearchState {
            standalone_pids,
            foreground: GetForegroundWindow(),
            best: None,
        };
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut state as *mut _ as isize));
        state.best.map(|(_, rect)| rect)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn find_tft_client_rect() -> Option<TftWindowRect> {
    None
}

#[cfg(target_os = "windows")]
pub struct CaptureBuffer {
    width: u32,
    height: u32,
    hdc_mem: windows::Win32::Graphics::Gdi::HDC,
    hbm: windows::Win32::Graphics::Gdi::HBITMAP,
}

#[cfg(target_os = "windows")]
unsafe impl Send for CaptureBuffer {}

#[cfg(target_os = "windows")]
impl Default for CaptureBuffer {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            hdc_mem: windows::Win32::Graphics::Gdi::HDC::default(),
            hbm: windows::Win32::Graphics::Gdi::HBITMAP::default(),
        }
    }
}

#[cfg(target_os = "windows")]
impl CaptureBuffer {
    fn reset_gdi(&mut self) {
        use windows::Win32::Graphics::Gdi::{DeleteDC, DeleteObject};
        unsafe {
            if !self.hbm.is_invalid() {
                let _ = DeleteObject(self.hbm);
                self.hbm = Default::default();
            }
            if !self.hdc_mem.is_invalid() {
                let _ = DeleteDC(self.hdc_mem);
                self.hdc_mem = Default::default();
            }
        }
        self.width = 0;
        self.height = 0;
    }
}

#[cfg(target_os = "windows")]
impl Drop for CaptureBuffer {
    fn drop(&mut self) {
        self.reset_gdi();
    }
}

#[cfg(not(target_os = "windows"))]
#[derive(Default)]
pub struct CaptureBuffer;

#[cfg(target_os = "windows")]
pub fn capture_client_rect_reused(
    cache: &mut CaptureBuffer,
    rect: TftWindowRect,
    capture_excluded: bool,
) -> anyhow::Result<RgbaImage> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, GetDC, GetDIBits, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, SRCCOPY,
    };

    let len = rect.buffer_len()?;
    let w = i32::try_from(rect.width)?;
    let h = i32::try_from(rect.height)?;

    let foreground_ok = if capture_excluded {
        is_tft_or_self_foreground(rect)
    } else {
        is_tft_foreground(rect)
    };
    anyhow::ensure!(
        foreground_ok,
        "TFT is not in the foreground; desktop pixels would be unreliable"
    );

    unsafe {
        let mut out = Vec::new();
        out.try_reserve_exact(len)?;
        out.resize(len, 0u8);

        let hdc_screen = GetDC(HWND(std::ptr::null_mut()));
        if hdc_screen.is_invalid() {
            anyhow::bail!("GetDC failed");
        }
        if cache.width != rect.width
            || cache.height != rect.height
            || cache.hdc_mem.is_invalid()
            || cache.hbm.is_invalid()
        {
            cache.reset_gdi();
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            if hdc_mem.is_invalid() {
                ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);
                anyhow::bail!("CreateCompatibleDC failed");
            }
            let hbm = CreateCompatibleBitmap(hdc_screen, w, h);
            if hbm.is_invalid() {
                let _ = windows::Win32::Graphics::Gdi::DeleteDC(hdc_mem);
                ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);
                anyhow::bail!("CreateCompatibleBitmap failed");
            }
            cache.hdc_mem = hdc_mem;
            cache.hbm = hbm;
            cache.width = rect.width;
            cache.height = rect.height;
        }

        let old_obj = SelectObject(cache.hdc_mem, cache.hbm);
        if old_obj.is_invalid() {
            ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);
            cache.reset_gdi();
            anyhow::bail!("SelectObject failed");
        }
        let blt = BitBlt(
            cache.hdc_mem,
            0,
            0,
            w,
            h,
            hdc_screen,
            rect.left,
            rect.top,
            SRCCOPY,
        );
        SelectObject(cache.hdc_mem, old_obj);
        ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [Default::default()],
        };

        let rows = GetDIBits(
            cache.hdc_mem,
            cache.hbm,
            0,
            h as u32,
            Some(out.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        blt?;
        if rows != h {
            anyhow::bail!("GetDIBits returned {rows}/{h} scanlines");
        }

        for px in out.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        RgbaImage::from_raw(rect.width, rect.height, out)
            .ok_or_else(|| anyhow::anyhow!("Failed to wrap captured RGBA buffer"))
    }
}

#[cfg(target_os = "windows")]
pub fn capture_client_rect(
    rect: TftWindowRect,
    capture_excluded: bool,
) -> anyhow::Result<RgbaImage> {
    let mut tmp = CaptureBuffer::default();
    capture_client_rect_reused(&mut tmp, rect, capture_excluded)
}

#[cfg(not(target_os = "windows"))]
pub fn capture_client_rect_reused(
    _cache: &mut CaptureBuffer,
    _rect: TftWindowRect,
    _capture_excluded: bool,
) -> anyhow::Result<RgbaImage> {
    anyhow::bail!("Win32 BitBlt capture is only available on Windows")
}

#[cfg(not(target_os = "windows"))]
pub fn capture_client_rect(
    _rect: TftWindowRect,
    _capture_excluded: bool,
) -> anyhow::Result<RgbaImage> {
    anyhow::bail!("Win32 BitBlt capture is only available on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_identity_matches_game_binary_not_the_launcher() {
        assert!(is_standalone_game_exe("tftclient-Win64-Shipping.EXE"));
        assert!(!is_standalone_game_exe("TFTClient.exe"));
        assert!(!is_standalone_game_exe(
            "Other-TFTClient-Win64-Shipping.exe"
        ));
    }

    #[test]
    fn capture_size_validation_handles_4k_and_rejects_oversized_buffers() {
        let mut rect = TftWindowRect {
            #[cfg(target_os = "windows")]
            hwnd: Default::default(),
            standalone: false,
            left: 0,
            top: 0,
            width: 3840,
            height: 2160,
        };
        assert_eq!(rect.buffer_len().unwrap(), 3840 * 2160 * 4);
        rect.left = -1920;
        assert_eq!(rect.hud_bounds(), Some((-1920, 0, 3840, 2160)));
        rect.left = 0;
        rect.left = i32::MAX;
        assert_eq!(rect.hud_bounds(), None);
        for (width, height) in [(0, 1080), (u32::MAX, 1), (16384, 16384)] {
            rect.width = width;
            rect.height = height;
            assert!(rect.buffer_len().is_err());
            assert_eq!(rect.hud_bounds(), None);
        }
    }

    #[test]
    fn spatial_hud_visibility_tracks_foreground_user_intent_and_active_items() {
        assert!(should_show_spatial_hud(
            DataSourceMode::Mock,
            true,
            false,
            true
        ));
        assert!(!should_show_spatial_hud(
            DataSourceMode::Mock,
            false,
            false,
            true
        ));
        assert!(!should_show_spatial_hud(
            DataSourceMode::Mock,
            true,
            false,
            false
        ));
        assert!(should_show_spatial_hud(
            DataSourceMode::Live,
            true,
            true,
            true
        ));
        assert!(!should_show_spatial_hud(
            DataSourceMode::Live,
            true,
            false,
            true
        ));
        assert!(!should_show_spatial_hud(
            DataSourceMode::Live,
            false,
            true,
            true
        ));
        assert!(!should_show_spatial_hud(
            DataSourceMode::Live,
            true,
            true,
            false
        ));
    }

    #[test]
    fn fullscreen_rect_guard_accepts_fullscreen_and_rejects_windowed() {
        for (w, h) in [
            (1920, 1080),
            (2560, 1440),
            (1440, 900),
            (1024, 768),
            (2560, 1080),
        ] {
            assert!(is_fullscreen_rect(w, h, w, h));
        }
        assert!(is_fullscreen_rect(1916, 1076, 1920, 1080));
        assert!(is_fullscreen_rect(1924, 1084, 1920, 1080));
        assert!(!is_fullscreen_rect(1904, 1001, 1920, 1080));
        assert!(!is_fullscreen_rect(1280, 720, 1920, 1080));
        assert!(!is_fullscreen_rect(2560, 1440, 1920, 1080));
        assert!(!is_fullscreen_rect(600, 400, 600, 400));
    }
}
