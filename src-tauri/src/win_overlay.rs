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
    pub fn overlay_position(&self, previous_origin: Option<(i32, i32)>, current: Option<(i32, i32)>) -> Option<(i32, i32)> {
        match previous_origin {
            None => self.left.checked_add(16).zip(self.top.checked_add(60)),
            Some((x, y)) => {
                let (cx, cy) = current?;
                Some((i32::try_from(cx as i64 + self.left as i64 - x as i64).ok()?,
                    i32::try_from(cy as i64 + self.top as i64 - y as i64).ok()?))
            }
        }
    }

    /// Physical `(left, top, width, height)` bounds for the full-client `hud` spatial canvas.
    pub fn hud_bounds(&self) -> Option<(i32, i32, u32, u32)> {
        self.buffer_len().ok()?;
        let _right = self.left.checked_add(i32::try_from(self.width).ok()?)?;
        let _bottom = self.top.checked_add(i32::try_from(self.height).ok()?)?;
        Some((self.left, self.top, self.width, self.height))
    }

    fn buffer_len(&self) -> anyhow::Result<usize> {
        let pixels = (self.width as usize).checked_mul(self.height as usize)
            .ok_or_else(|| anyhow::anyhow!("Capture dimensions overflow"))?;
        anyhow::ensure!(self.width > 0 && self.height > 0 && self.width <= 16384
            && self.height <= 16384 && pixels <= 64 * 1024 * 1024, "Unsupported capture dimensions");
        pixels.checked_mul(4).ok_or_else(|| anyhow::anyhow!("Capture buffer overflow"))
    }
}

/// Decide whether the full-client spatial `hud` window should be visible.
pub fn should_show_spatial_hud(
    mode: DataSourceMode,
    dock_visible: bool,
    foreground_ok: bool,
    has_spatial_items: bool,
) -> bool {
    if !dock_visible || !has_spatial_items {
        return false;
    }
    match mode {
        DataSourceMode::Mock => true,
        DataSourceMode::Live => foreground_ok,
    }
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

#[cfg(target_os = "windows")]
pub fn apply_win32_noactivate_clickthrough(raw_hwnd: *mut std::ffi::c_void) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TRANSPARENT,
    };
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let flags = (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as isize;
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, current | flags);
    }
}

#[cfg(any(windows, test))]
fn is_standalone_game_exe(name: &str) -> bool {
    name.eq_ignore_ascii_case("TFTClient-Win64-Shipping.exe")
}

#[cfg(windows)]
pub fn find_tft_client_rect() -> Option<TftWindowRect> {
    use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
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
                if len <= 0 { return BOOL(1); }
                let mut buf = vec![0; len as usize + 1];
                let copied = GetWindowTextW(hwnd, &mut buf);
                let title = String::from_utf16_lossy(&buf[..copied.max(0) as usize]).to_ascii_lowercase();
                if !title.contains("league of legends (tm) client") || title.contains("tft overlay") {
                    return BOOL(1);
                }
            }
            let mut rect = RECT::default();
            if GetClientRect(hwnd, &mut rect).is_err() { return BOOL(1); }
            let width = (rect.right - rect.left).max(0) as u32;
            let height = (rect.bottom - rect.top).max(0) as u32;
            if width < 640 || height < 480 { return BOOL(1); }
            let mut point = POINT { x: rect.left, y: rect.top };
            if !ClientToScreen(hwnd, &mut point).as_bool() { return BOOL(1); }

            let rank = 2 * u8::from(standalone) + u8::from(hwnd == state.foreground);
            if state.best.as_ref().is_none_or(|(best, _)| rank > *best) {
                state.best = Some((rank, TftWindowRect {
                    hwnd, standalone, left: point.x, top: point.y, width, height,
                }));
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
                let len = entry.szExeFile.iter().position(|&unit| unit == 0).unwrap_or(entry.szExeFile.len());
                if is_standalone_game_exe(&String::from_utf16_lossy(&entry.szExeFile[..len])) {
                    standalone_pids.push(entry.th32ProcessID);
                }
                next = Process32NextW(snapshot, &mut entry);
            }
            let _ = CloseHandle(snapshot);
        }
        let mut state = SearchState { standalone_pids, foreground: GetForegroundWindow(), best: None };
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut state as *mut _ as isize));
        state.best.map(|(_, rect)| rect)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn find_tft_client_rect() -> Option<TftWindowRect> {
    None
}

#[cfg(target_os = "windows")]
pub fn capture_client_rect(rect: TftWindowRect) -> anyhow::Result<RgbaImage> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY,
        SelectObject,
    };

    let len = rect.buffer_len()?;
    let w = i32::try_from(rect.width)?;
    let h = i32::try_from(rect.height)?;

    anyhow::ensure!(is_tft_or_self_foreground(rect),
        "TFT is not in the foreground; desktop pixels would be unreliable");

    unsafe {
        let mut buf = Vec::new();
        buf.try_reserve_exact(len)?;
        buf.resize(len, 0u8);
        let hdc_screen = GetDC(HWND(std::ptr::null_mut()));
        if hdc_screen.is_invalid() {
            anyhow::bail!("GetDC failed");
        }
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.is_invalid() {
            ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);
            anyhow::bail!("CreateCompatibleDC failed");
        }
        let hbm = CreateCompatibleBitmap(hdc_screen, w, h);
        if hbm.is_invalid() {
            let _ = DeleteDC(hdc_mem);
            ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);
            anyhow::bail!("CreateCompatibleBitmap failed");
        }

        let old_obj = SelectObject(hdc_mem, hbm);
        if old_obj.is_invalid() {
            let _ = DeleteObject(hbm);
            let _ = DeleteDC(hdc_mem);
            ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);
            anyhow::bail!("SelectObject failed");
        }
        let blt = BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, rect.left, rect.top, SRCCOPY);
        // GetDIBits requires the bitmap to be deselected from every device context.
        SelectObject(hdc_mem, old_obj);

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
            hdc_mem,
            hbm,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);

        blt?;
        if rows != h {
            anyhow::bail!("GetDIBits returned {rows}/{h} scanlines");
        }

        // Convert BGRA -> RGBA in place
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        RgbaImage::from_raw(rect.width, rect.height, buf)
            .ok_or_else(|| anyhow::anyhow!("Failed to wrap captured RGBA buffer"))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn capture_client_rect(_rect: TftWindowRect) -> anyhow::Result<RgbaImage> {
    anyhow::bail!("Win32 BitBlt capture is only available on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_identity_matches_game_binary_not_the_launcher() {
        assert!(is_standalone_game_exe("tftclient-Win64-Shipping.EXE"));
        assert!(!is_standalone_game_exe("TFTClient.exe"));
        assert!(!is_standalone_game_exe("Other-TFTClient-Win64-Shipping.exe"));
    }

    #[test]
    fn capture_size_validation_handles_4k_and_rejects_oversized_buffers() {
        let mut rect = TftWindowRect {
            #[cfg(target_os = "windows")]
            hwnd: Default::default(),
            standalone: false, left: 0, top: 0, width: 3840, height: 2160,
        };
        assert_eq!(rect.buffer_len().unwrap(), 3840 * 2160 * 4);
        rect.left = -1920;
        assert_eq!(rect.overlay_position(None, None), Some((-1904, 60)));
        assert_eq!(rect.hud_bounds(), Some((-1920, 0, 3840, 2160)));
        rect.left = 0;
        assert_eq!(rect.overlay_position(Some((-1920, 0)), Some((-1800, 100))), Some((120, 100)));
        assert_eq!(rect.overlay_position(Some((0, 0)), Some((900, 400))), Some((900, 400)));
        rect.left = i32::MAX;
        assert_eq!(rect.overlay_position(None, None), None);
        assert_eq!(rect.hud_bounds(), None);
        for (width, height) in [(0, 1080), (u32::MAX, 1), (16384, 16384)] {
            rect.width = width; rect.height = height;
            assert!(rect.buffer_len().is_err());
            assert_eq!(rect.hud_bounds(), None);
        }
    }

    #[test]
    fn spatial_hud_visibility_tracks_foreground_dock_and_active_items() {
        assert!(should_show_spatial_hud(DataSourceMode::Mock, true, false, true));
        assert!(!should_show_spatial_hud(DataSourceMode::Mock, false, false, true));
        assert!(!should_show_spatial_hud(DataSourceMode::Mock, true, false, false));
        assert!(should_show_spatial_hud(DataSourceMode::Live, true, true, true));
        assert!(!should_show_spatial_hud(DataSourceMode::Live, true, false, true));
        assert!(!should_show_spatial_hud(DataSourceMode::Live, false, true, true));
        assert!(!should_show_spatial_hud(DataSourceMode::Live, true, true, false));
    }
}
