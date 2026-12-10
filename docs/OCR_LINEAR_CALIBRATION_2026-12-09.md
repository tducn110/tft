# Báo cáo Hiệu chỉnh Tuyến tính OCR/CV & Khóa Fullscreen TFT

Ngày đo: 2026-12-09 · Phạm vi: Client TFT PC ở chế độ **Fullscreen / Borderless Fullscreen** (`is_fullscreen_rect`).

## 1. Quy tắc hợp đồng Fullscreen-Only

- Trên Windows, `find_tft_client_rect()` (`src-tauri/src/win_overlay.rs`) truy vấn kích thước màn hình chứa cửa sổ game qua `MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)` + `GetMonitorInfoW` và gọi `is_fullscreen_rect(win_w, win_h, mon_w, mon_h)` với dung sai DPI `+/-4px`.
- Mọi cửa sổ TFT chạy **Windowed** (ví dụ `1904x1001` hoặc `1280x720` trên màn `1920x1080`) đều bị bỏ qua: Spatial HUD và OCR/CV chỉ bám khi client lấp đầy màn hình thực tế.

## 2. Phương trình chiếu tuyến tính neo theo chiều cao (`H / 1080`)

Riot scale toàn bộ cụm HUD TFT theo tỷ lệ tuyến tính của chiều cao màn hình `s = H / 1080` thay vì kéo giãn theo chiều rộng `W`:

- **Nhóm giữa (`HudAnchor::Center`)**: neo vào tâm ngang `W / 2`
  - `x(W, H) = W / 2 + m_x * H`, trong đó `m_x = (x_1080 - 960) / 1080`
- **Nhóm mép trái (`HudAnchor::Left`)**: neo mép trái `x = 0`
  - `x(H) = m_x * H`, trong đó `m_x = x_1080 / 1080`
- **Nhóm mép phải (`HudAnchor::Right`)**: neo mép phải `x = W`
  - `x(W, H) = W - m_r * H`, trong đó `m_r = (1920 - x_1080) / 1080`
- **Tung độ & kích thước cho cả 3 nhóm**:
  - `y(H) = m_y * H` (`m_y = y_1080 / 1080`)
  - `w(H) = m_w * H` (`m_w = w_1080 / 1080`)
  - `h(H) = m_h * H` (`m_h = h_1080 / 1080`)

Cài đặt đồng bộ tại:
- Backend Rust: `crates/tft-core/src/coords.rs` (`HudAnchor`, `NormalizedRect::to_pixel_rect_anchored`, `crop_region_anchored`), dùng trực tiếp trong `crates/tft-core/src/ocr.rs` và `crates/tft-core/src/board/cv.rs`.
- Frontend Spatial HUD: `src/coords.ts` (`HudAnchor`, `projectAnchoredRect`) và `src/windows/SpatialHudApp.tsx`.

| Vùng HUD / CV | Neo (`HudAnchor`) | Gốc 1080p `(x, y, w, h)` | Hệ số ngang `m_x` (hoặc `m_r`) | `m_y` | `m_w` | `m_h` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `stage` | `Center` | `(742, 8, 150, 32)` | `-0.20185` | `0.00741` | `0.13889` | `0.02963` |
| `gold` | `Center` | `(1011, 890, 54, 29)` | `+0.04722` | `0.82407` | `0.05000` | `0.02685` |
| `level` | `Center` | `(342, 885, 70, 32)` | `-0.57222` | `0.81944` | `0.06481` | `0.02963` |
| `shop_0..4` | `Center` | `(482..1287, 1039, 134, 29)` | `-0.44259 .. +0.30278` (bước `+0.18634`) | `0.96204` | `0.12407` | `0.02685` |
| `aug_0..2` | `Center` | `(417 / 825 / 1230, 524, 270, 56)` | `-0.50278 / -0.12500 / +0.25000` | `0.48519` | `0.25000` | `0.05185` |
| `board_hexes[0..27]` | `Center` | `(532 + c*116 + stg, 342 + r*78, 86, 58)` | `-0.39630 .. +0.30370` | `0.31667 .. 0.53333` | `0.07963` | `0.05370` |
| `bench_slots[0..8]` | `Center` | `(356 + i*122, 672, 98, 62)` | `-0.55926 .. +0.34444` | `0.62222` | `0.09074` | `0.05741` |
| `item_bench_slots[0..9]` | `Left` | `(10, 262 + i*53.9, 44, 42)` | `m_x = 0.00926` | `0.24259 .. 0.69167` | `0.04074` | `0.03889` |
| `trait_panel` | `Left` | `(60, 258, 200, 520)` | `m_x = 0.05556` | `0.23889` | `0.18519` | `0.48148` |
| `inspect_panel` | `Right` | `(1680, 165, 224, 645)` | `m_r = 0.22222` | `0.15278` | `0.20741` | `0.59722` |

## 3. Biểu đồ tuyến tính & Tỷ lệ thành công thực nghiệm (Fullscreen-Only)

```mermaid
xychart-beta
    title "Đường tuyến tính khoảng cách Shop0 tới W/2 và bước ô Shop theo chiều cao H (px)"
    x-axis ["H=720", "H=768", "H=900", "H=1080", "H=1440"]
    y-axis "Khoảng cách / Bước ngang (px)" 0 --> 700
    line [319, 340, 398, 478, 637]
    line [134, 143, 168, 201, 268]
```

_Dữ liệu đường trên: `|x_shop0 - W/2| = 478 * H / 1080` (`319, 340, 398, 478, 637` px) và đường dưới: `shop_step = 201.25 * H / 1080` (`134, 143, 168, 201, 268` px)._

```mermaid
xychart-beta
    title "Tỷ lệ OCR nhận diện đúng (%) trên ảnh Fullscreen: Trước (Stretch) vs Sau (Linear H/1080)"
    x-axis ["1024x768 (4:3)", "1280x720 (16:9)", "1440x900 (16:10)", "1600x900 (16:9)", "1920x1080 (16:9)", "2560x1440 (16:9)"]
    y-axis "Tỷ lệ thành công (%)" 0 --> 100
    bar [12.5, 100, 62.5, 100, 100, 100]
    line [100, 100, 100, 100, 100, 100]
```

## 4. Bảng đối chiếu đo trực tiếp trên `TftOcrEngine::scan_frame_opts` (Release)

Đo trực tiếp qua crate `tft-core` (`PP-OCRv5 mobile det + latin rec`) trên bộ ảnh TFT Fullscreen thật:

| Độ phân giải & Tỷ lệ | Ảnh kiểm thử | Trước (`x * W` Stretch) | Sau (`to_pixel_rect_anchored` `H / 1080`) | Độ trễ `scan_frame_opts` (cold) | Chi tiết trường đọc đúng sau tích hợp |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `1024x768` (`4:3`) | `readtft_1024x768.png` | **1/8 (12.5%)** | **8/8 (100%)** | `249ms` | `stage=2-1`, `gold=8`, `level=3`, `shop=5/5` (`Soraka, Senna, Udyr, Senna, Kha'Zix`) |
| `1280x720` (`16:9`) | `readtft_720p.png` | **8/8 (100%)** | **8/8 (100%)** | `192ms` | `stage=2-1`, `gold=1`, `level=3`, `shop=5/5` (`Soraka, Senna, Udyr, Senna, Kha'Zix`) |
| `1440x900` (`16:10`) | `readtft_1440x900.png` | **5/8 (62.5%)** | **8/8 (100%)** | `238ms` | `stage=1-4`, `gold=4`, `level=3`, `shop=5/5` (`Vayne, Olaf, Nautilus, Kha'Zix, Udyr`) |
| `1600x900` (`16:9`) | `readtft_900p.png` | **8/8 (100%)** | **8/8 (100%)** | `241ms` | `stage=1-4`, `gold=4`, `level=3`, `shop=5/5` (`Vayne, Olaf, Nautilus, Kha'Zix, Udyr`) |
| `1920x1080` (`16:9`) | `hud_mock_1080p.png`, `interp_1..2.png` | **100%** | **100%** | `375–623ms` | `hud_mock` (`3-2`, `46`, `6`, `5/5` shop, `3/3` lõi); `interp_0..3` bench `9/5/4/4` & `3` hex |
| `2560x1440` (`16:9`) | `aug_demo_2.png`, `aug_demo_3.png` | **4/4 (100%)** (stage + 3 lõi) | **4/4 (100%)** (stage + 3 lõi) | `600–606ms` | `aug_cv=true`, `2-1` + 3 Lõi Vàng; `3-2` + 3 Lõi Kim Cương |


> 2026-12-10: các hàng `gold`, `level`, `trait_panel`, `inspect_panel`, `item_bench_slots` được đo lại trên bố cục TFT Set 19 (client VN, 1080p); bố cục cũ (`readtft_*`) không còn đúng. Cột đồ ghim mép trái (`Left`).
