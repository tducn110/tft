<!-- trustmebro -->
<!-- Contract: keep the first line exactly `<!-- trustmebro -->`; the hooks ignore files without it. Format version: tmb:format=1. -->
# Plan: TFT Overlay VN v2 — Spatial In-Game HUD, Hextech UI & Hybrid Board Awareness

Kế hoạch này nâng cấp dự án từ một hộp panel tĩnh `380x480` ở góc trái màn hình (`LAYOUT.md`) thành hệ thống Overlay không gian thực thụ cho TFT Client Tiếng Việt (Set 19), tổng hợp từ hiện trạng source code, `README.md` và `COACHINGTFT-SCOPE.md`. Lộ trình được tách thành 4 Milestone độc lập theo mức độ rủi ro kỹ thuật: ưu tiên giải quyết kiến trúc 2 cửa sổ neo tọa độ trực tiếp lên 3 thẻ Lõi và 5 ô Shop trước, tiếp theo là đại tu giao diện Hextech kèm hệ thống icon thật, sau đó mở rộng sang nhận diện bàn cờ/hàng chờ theo hướng Hybrid, và cuối cùng kiểm chứng trên bộ ảnh chụp cùng môi trường Windows TFT VN thực tế.

---

## 0. Decisions

| Topic | What the sources say / options | Decision | Why |
| :--- | :--- | :--- | :--- |
| Kiến trúc cửa sổ Overlay không gian | Hiện tại chỉ có 1 cửa sổ `overlay` kích thước `380x480` tại `(left + 16, top + 60)` (`src-tauri/tauri.conf.json`), không thể gắn chữ lên thẻ Lõi/Shop giữa màn hình; biến `debug_boxes` đang bỏ không. Có 2 lựa chọn: 1 cửa sổ full-screen bật/tắt xuyên chuột động, hoặc tách 2 cửa sổ Tauri. | Tách 2 cửa sổ Tauri v2: `hud` (Full-Client Spatial Canvas xuyên chuột 100%, không nhận focus, bám sát `TftWindowRect`) và `overlay` (Control Dock gọn + Drawer tra cứu đóng/mở nhanh). | Tránh hoàn toàn lỗi kẹt click chuột vào cửa sổ TFT trong giao tranh hoặc lúc chọn Lõi/roll Shop, đồng thời cho phép vẽ trực tiếp lên tọa độ 3 Lõi, 5 ô Shop và 28 ô bàn cờ. |
| Cơ chế đọc tướng trên bàn cờ & hàng chờ | Riot Live Client API (`127.0.0.1:2999`) không trả danh sách tướng trên bàn/hàng chờ (`crates/tft-core/src/live_api.rs`), còn tướng trên bàn 7x4 là model 3D không có nhãn chữ cố định như Shop. Có 3 hướng: chỉ OCR gián tiếp, Hybrid CV + OCR, hoặc train full YOLO ONNX cho 94 tướng 3D. | Chọn **Hybrid thực dụng**: CV nhẹ phát hiện ô Hex/Bench có tướng + cấp sao (1-3 sao qua thanh máu/cụm sao) ở pha chuẩn bị, kết hợp `PP-OCRv5` đọc cột Tộc/Hệ bên trái và khung Inspect tướng bên phải khi người chơi click phải. | Không cần đọc RAM/inject, không tốn hàng chục MB model 3D dễ vỡ khi có skin/hiệu ứng, nhưng vẫn biết chính xác vị trí ô có tướng, cấp sao, kích hoạt Tộc/Hệ và định danh tướng/đồ đang kiểm tra. |
| Thiết kế giao diện & mật độ thông tin | `src/App.tsx` dài 1.514 dòng, nhồi mọi tab vào khung `slate-950` chữ `9px-10px` và không có bất kỳ icon ảnh nào (`TftDataset` schema v2 chưa lưu URL/path icon). | Đại tu theo phong cách **Hextech tối gọn + Icon thật** (DataDragon `vi_VN` & CommunityDragon có fallback offline), tự ẩn/hiện theo pha trận đấu, gắn đủ Hạng + Độ hợp bài + Tóm tắt hiệu ứng 2 dòng ngay tại 3 thẻ Lõi. | Giải quyết triệt để cảm giác giao diện thô/rối mắt và giúp người chơi đọc quyết định ngay tại điểm nhìn trong game mà không phải đảo mắt lên góc trái. |
| Ràng buộc tương tác & chính sách Riot | `README.md` và `COACHINGTFT-SCOPE.md` ghi rõ không đọc RAM/inject, không hiển thị winrate/avg placement của Lõi trong trận. | Giữ nguyên nguyên tắc chỉ đọc qua Win32 `BitBlt` + Live API `:2999`, chỉ hiển thị lớp phủ trực quan (không giả lập click/phím vào client game), chấm Lõi theo Tier + Synergy bài ghim. | Giữ an toàn kiến trúc non-intrusive với Vanguard và nhất quán với ranh giới sản phẩm đã chốt. |

---

## 1. Objectives

**General objective.** Biến TFT Overlay VN từ một bảng tra cứu chữ đặt lệch góc thành một lớp phủ HUD không gian bám sát màn hình TFT, có giao diện Hextech trực quan kèm icon đầy đủ và nhận diện được trạng thái bàn cờ/hàng chờ ở pha chuẩn bị.

**Specific objectives.**
1. Neo chính xác thẻ thông tin trực tiếp lên 3 thẻ Lõi nâng cấp (Hạng, Độ hợp bài, Tóm tắt hiệu ứng) và viền gợi ý MUA lên 5 ô Shop trên khung hình game mà không chặn bất kỳ thao tác chuột nào trong TFT.
2. Tách `src/App.tsx` (1.514 dòng) thành kiến trúc frontend theo module cho 2 cửa sổ (`hud` và `overlay`), nâng cấp `TftDataset` lên schema v3 có đầy đủ icon Tướng, Trang bị, Tộc/Hệ, Lõi và hệ màu Hextech.
3. Xây dựng pipeline Hybrid nhận diện 28 ô bàn cờ + 9 ô hàng chờ (ô có tướng, cấp 1-3 sao, cột Tộc/Hệ kích hoạt, khung Inspect tướng) và hiển thị gợi ý sai lệch vị trí so với đội hình đang ghim trực tiếp trên bàn cờ.
4. Chuẩn hóa bộ test hồi quy với ảnh chụp màn hình TFT VN thực tế (1080p/1440p, DPI 100%-150%) và đóng gói hoàn chỉnh 2 bản Windows (`Portable` và `Setup`).

**Deliverables.** Mã nguồn Rust (`crates/tft-core`, `src-tauri`) + React (`src/`), dataset Set 19 schema v3 kèm metadata icon, bộ test tự động (`cargo test`, `npm test`), và 2 gói cài đặt Windows NSIS từ GitHub Actions.

---

## 2. Technical design

### 2.1 Kiến trúc 2 cửa sổ Tauri v2 & Đồng bộ tọa độ Win32 (`src-tauri/`)
- **`hud` window (Spatial Canvas)**: Cấu hình trong `src-tauri/tauri.conf.json` và khởi tạo Win32 extended styles (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` kết hợp `set_ignore_cursor_events(true)`), `decorations: false`, `transparent: true`, `skipTaskbar: true`. Cửa sổ này luôn khớp tọa độ vật lý `(rect.left, rect.top, rect.width, rect.height)` của `TftWindowRect` từ `win_overlay::find_tft_client_rect`. Khi TFT thu nhỏ hoặc mất foreground (trừ khi bật chế độ xem thử Demo Mock), `hud` tự ẩn để không vẽ đè lên ứng dụng khác.
- **`overlay` window (Control Dock & Drawer)**: Thu gọn mặc định thành một thanh Hextech Pill mỏng (`360x48`) neo sát mép trên cửa sổ game (hiển thị Vòng, Cấp, Vàng, Máu, nhịp Kinh tế 1 dòng và nút mở nhanh Drawer). Khi mở Drawer (`400x560`) mới bung các tab Đội hình, Bàn cờ, Ghép đồ, Tinh chỉnh.
- **Routing đa cửa sổ trên cùng bundle Vite**: `src/main.tsx` đọc label cửa sổ Tauri (`getCurrentWebviewWindow().label` hoặc query `?window=hud`) để mount `SpatialHudApp` hoặc `DockApp`, dùng chung payload sự kiện `overlay:snapshot`.

### 2.2 Hợp đồng neo tọa độ không gian (Spatial Anchoring Contract)
- Dùng chung `NormalizedRect::adjusted(&calibration)` (`crates/tft-core/src/coords.rs`) cho cả backend crop OCR lẫn frontend định vị CSS (`left/top/width/height` theo `%` của `hud` window), bảo đảm vùng đọc OCR ở đâu thì nhãn overlay đính chính xác ở đó:
  - **Overlay 3 Lõi nâng cấp**: Neo ngay mép dưới/trên khung `augment_slots[0..3]`. Mỗi thẻ hiển thị badge Hạng (`S/A/B/C`), nhãn `NÊN CHỌN` hoặc `Hợp bài ghim`, viền bậc Lõi (Bạc/Vàng/Kim Cương) và 2 dòng tóm tắt công dụng tiếng Việt từ `AugmentChoiceState.description`. Tự biến mất ngay khi người chơi chọn xong Lõi (`state.augments` rỗng).
  - **Overlay 5 ô Shop**: Neo sát viền trên `shop_slots[0..5]`. Chỉ vẽ khung sáng vàng/ngọc + badge `MUA - Chủ lực` / `MUA - Giữ máu` trên đúng các ô có `slot.should_buy == true`, giữ hoàn toàn trong suốt ở các ô không cần mua.
  - **Khung Debug / Calibration trực tiếp**: Kết nối trường `debug_boxes` sẵn có trong `AppState` vào `SpatialHudApp` để khi người dùng kéo thanh trượt căn chỉnh trong tab Tinh chỉnh, các khung dây (`stage`, `gold`, `level`, `shop_slots`, `augment_slots`, `board_hexes`, `trait_panel`, `inspect_panel`) hiện trực tiếp lên màn hình game theo thời gian thực.

### 2.3 Hệ thống Icon Asset & Tách module Giao diện Hextech (`crates/tft-core/`, `scripts/`, `src/`)
- **Dataset Schema v3 (`TftDataset`)**: Nâng `DATASET_SCHEMA_VERSION` lên `3` trong `crates/tft-core/src/data.rs` và `scripts/build-tft-data.py`. Bổ sung trường `icon_url: String` cho `ChampionInfo`, `ItemInfo`, `TraitInfo`, `AugmentInfo` từ Riot DataDragon (`ddragon.leagueoflegends.com/cdn/<patch>/img/...`) và CommunityDragon (cho Lõi/Tộc hệ đặc thù Set 19), đồng thời cập nhật `sync_latest_dataset` giữ và làm mới `icon_url`. Mọi component ảnh đều có `<AssetIcon>` fallback bằng khung màu giá tiền (1v-5v) + chữ viết tắt khi mất mạng.
- **Cấu trúc module `src/` mới**:
  - `src/windows/SpatialHudApp.tsx`: Lớp phủ không gian toàn màn hình game (Lõi, Shop, Bàn cờ, Debug wireframe).
  - `src/windows/DockApp.tsx`: Thanh Hextech Top Pill + Drawer thu mở.
  - `src/features/comps/`: Danh sách bài meta bằng lưới avatar tướng + icon đồ chuẩn, thẻ bài đang ghim và `PivotFinder`.
  - `src/features/items/`: Túi mảnh đồ bấm bằng icon trực quan và bảng ghép đồ nhanh.
  - `src/features/board/`: `BoardBuilder` 7x4 hiển thị avatar tướng, khung sao và icon 3 món đồ.
  - `src/features/calibrate/`: Căn chỉnh tọa độ kèm bật/tắt khung `debug_boxes` trực tiếp trên màn hình game và bảng chẩn đoán OCR/Board.
  - `src/components/ui/`: Hệ design token Hextech trong `src/styles.css` (nền kính tối `#090d16/90`, viền vàng đồng `#c89b3c`, nhấn xanh Hextech `#0ac8b9`, phân cấp chữ rõ ràng từ `11px` đến `14px`, loại bỏ các dải chữ `8px-9px` khó đọc).

### 2.4 Pipeline Hybrid Nhận diện Bàn cờ & Hàng chờ (`crates/tft-core/src/board.rs`)
- **Mở rộng vùng chuẩn hóa 16:9 (`HudCalibration`)**:
  - `board_hexes: [NormalizedRect; 28]`: Tâm và vùng tìm thanh máu/cụm sao của 28 ô lục giác sân nhà theo phối cảnh isometric 16:9 (4 hàng x 7 cột, hàng lẻ lệch nửa ô).
  - `bench_slots: [NormalizedRect; 9]`: 9 ô hàng chờ phía dưới bàn cờ.
  - `trait_panel: NormalizedRect`: Vùng danh sách Tộc/Hệ kích hoạt bên mép trái màn hình.
  - `inspect_panel: NormalizedRect`: Vùng thẻ thông tin tướng bên mép phải khi người chơi click phải vào một tướng trên bàn/hàng chờ (gồm tên tướng và vùng trang bị).
- **Thuật toán Hybrid trong `crates/tft-core/src/board.rs`**:
  1. **Pha quét**: Quét thanh máu + cụm sao trên `board_hexes` và `bench_slots` trong pha chuẩn bị (hoặc khi người dùng bấm quét thử), phân tích mật độ màu thanh máu đồng minh và cụm pixel ánh kim của 1-sao / 2-sao / 3-sao để xuất danh sách `OccupiedHex { board_index, detected_stars }`.
  2. **OCR Tộc/Hệ & Inspect**: Đưa `trait_panel` và `inspect_panel` vào batch cache hash FNV-1a của `TftOcrEngine`. Parse dòng Tộc/Hệ (ví dụ `4 Pháp Sư`, `2 Đấu Sĩ`) khớp với `catalog.dataset.traits`, và khớp tên tướng ở `inspect_panel` qua `catalog.match_champion`.
  3. **Hợp nhất `BoardState` & Đối chiếu bài ghim**: Lưu trạng thái bàn cờ của vòng hiện tại (`occupied_count`, `hexes`, `bench_occupied`, `observed_traits`, `inspected_unit`) vào `LiveGameState.board`. Khi có `pinned_comp`, `advisor::evaluate_board_positioning` đối chiếu các ô `core_units[].board_index` với `occupied_hexes` để chỉ ra ô chủ lực còn trống hoặc đặt lệch hàng, và vẽ vòng lục giác hướng dẫn (Ghost Hex) lên `SpatialHudApp` khi bật chế độ xem vị trí bàn cờ.

---

## 3. Environments

| Profile | Machine | Role |
| :--- | :--- | :--- |
| Dev & Headless Test | Linux workstation (`/home/pro/Downloads/tft`) | Phát triển Rust/React, chạy `cargo test`, `npm test`, `npm run build` và kiểm thử OCR/CV trên bộ fixture ảnh PNG 1080p/1440p. |
| Windows CI | GitHub Actions (`windows-latest`) | Build cross-target MSVC, đóng gói `Portable.exe` & `Setup.exe` qua `scripts/build-windows.ps1` và chạy `--self-test`. |
| Live Game Target | Windows 10/11 PC + `TFTClient-Win64-Shipping.exe` (`vi_VN`) | Kiểm chứng thực tế chế độ Borderless/Windowed, DPI scaling (100%/125%/150%), xuyên chuột 2 cửa sổ và độ chính xác tọa độ trong trận. |

---

## 4. Schedule (4 milestones + 1 proposed feature)

### Milestone 1: Spatial In-Game HUD Architecture (2-Window Tauri + Neo tọa độ Lõi & Shop)
**Build**
- Cấu hình thêm cửa sổ `hud` trong `src-tauri/tauri.conf.json` và cấp quyền IPC tương ứng trong `src-tauri/capabilities/default.json`.
- Nâng cấp `src-tauri/src/win_overlay.rs` và vòng lặp `spawn_polling_loop` trong `src-tauri/src/lib.rs` để đồng bộ vị trí/kích thước cửa sổ `hud` phủ khít `TftWindowRect`, áp cờ Win32 `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` để không bao giờ cướp focus của game, và tự ẩn `hud` khi cửa sổ game ẩn/mất foreground.
- Tách entry `src/main.tsx` để render `src/windows/SpatialHudApp.tsx` trên cửa sổ `hud` và giao diện điều khiển trên cửa sổ `overlay`.
- Triển khai trên `SpatialHudApp.tsx`: 3 thẻ overlay gắn trực tiếp vào tọa độ `augment_slots[0..3]` (hiển thị Hạng, nhãn `NÊN CHỌN` / `Hợp bài ghim`, bậc Lõi và 2 dòng mô tả công dụng), 5 khung viền gợi ý `MUA` gắn trực tiếp vào `shop_slots[0..5]`, và lớp khung dây `debug_boxes` thời gian thực.

**Measure**
- Viết unit test Rust cho phép tính đồng bộ hình học 2 cửa sổ (`hud` full-client rect + `overlay` dock offset) trên nhiều độ phân giải và màn hình âm tọa độ (`-1920, 0`).
- Mở rộng `tests/ui.test.cjs` kiểm chứng `SpatialHudApp` tính đúng `%` vị trí CSS từ `HudCalibration` cho cả 3 thẻ Lõi, 5 ô Shop và chế độ `debugBoxes = true`.

**Exit criteria**: Cả `cargo test` và `npm test` + `npm run build` đều pass; bật Demo Mock hoặc dữ liệu snapshot có 3 Lõi và Shop khớp bài ghim sẽ render đúng 3 thẻ chú thích tại tọa độ Lõi, viền MUA tại đúng ô Shop và bật/tắt được khung `debug_boxes`.

---

### Milestone 2: Modular Hextech UI & Real Asset Icon Pipeline
**Build**
- Nâng cấp `scripts/build-tft-data.py`, `crates/tft-core/data/tft_vi_set19.json` và `crates/tft-core/src/data.rs` lên `DATASET_SCHEMA_VERSION = 3` bổ sung `icon_url` cho toàn bộ Tướng, Trang bị, Tộc/Hệ và Lõi Set 19 (kèm kiểm tra schema và giữ tương thích khi `sync_latest_dataset`).
- Xây dựng hệ design token Hextech trong `src/styles.css` và bộ component dùng chung `src/components/ui/` (trong đó có `AssetIcon` tự động fallback sang badge màu giá tiền/chữ viết tắt khi offline).
- Tách `src/App.tsx` (1.514 dòng) thành `src/windows/DockApp.tsx` (thanh Top Pill thu gọn 48px + Drawer mở rộng) và 4 module `src/features/{comps,items,board,calibrate}/` dùng icon thật cho avatar tướng, công thức đồ, tộc/hệ và thẻ bài ghim.
- Áp dụng cơ chế hiển thị theo ngữ cảnh trận đấu: thanh Top Pill chỉ giữ chỉ số sống còn và nhịp kinh tế ngắn gọn; chi tiết đội hình/ghép đồ nằm gọn trong Drawer để giải phóng tầm nhìn.

**Measure**
- Kiểm tra `TftDataset::validate` xác nhận 100% tướng, mảnh đồ, trang bị ghép, tộc/hệ trong bundle Set 19 có trường icon hợp lệ.
- Kiểm tra kích thước và cấu trúc code: không còn file React đơn lẻ vượt quá 400 dòng; test SSR trong `tests/ui.test.cjs` xác nhận cả trạng thái Top Pill thu gọn, Drawer mở rộng và fallback khi ảnh lỗi.

**Exit criteria**: `cargo test`, `npm test`, `npm run build` pass; toàn bộ danh sách đội hình, bàn cờ 7x4, túi ghép đồ và thẻ Lõi hiển thị icon cùng giao diện Hextech mới thay cho các hộp chữ thô cũ.

---

### Milestone 3: Hybrid Board & Bench Awareness
**Build**
- Mở rộng `HudCalibration` (`crates/tft-core/src/types.rs`, `coords.rs`) thêm tọa độ chuẩn hóa 16:9 cho `board_hexes` (28 ô), `bench_slots` (9 ô), `trait_panel` (cột Tộc/Hệ trái) và `inspect_panel` (khung chi tiết tướng phải), giữ tương thích ngược khi đọc `calibration.json` cũ qua `#[serde(default)]`.
- Tạo module `crates/tft-core/src/board.rs` cài đặt bộ phát hiện ô có tướng + cấp sao (1-3 sao) từ mẫu thanh máu/cụm sao ở pha chuẩn bị, kết hợp đọc OCR có hash-cache cho `trait_panel` và `inspect_panel` trong `crates/tft-core/src/ocr.rs`.
- Bổ sung `BoardState` vào `LiveGameState`, cập nhật `MockReader` với dữ liệu bàn cờ mẫu qua các vòng, và thêm `evaluate_board_positioning` trong `crates/tft-core/src/advisor.rs` đối chiếu vị trí thực tế với `pinned_comp.core_units`.
- Hiển thị lớp phủ hướng dẫn vị trí bàn cờ (Ghost Hex markers cho ô thiếu tướng / đặt lệch vị trí chủ lực) trên `SpatialHudApp.tsx` kèm công tắc bật/tắt nhanh trên thanh Dock và thông tin chẩn đoán bàn cờ trong tab Tinh chỉnh.

**Measure**
- Đo thời gian xử lý frame đầy đủ (HUD + 28 ô Hex CV + Trait/Inspect OCR) trên fixture 1080p: tổng độ trễ trung bình khi có cache dưới 120ms và frame lạnh dưới 450ms để không vượt chu kỳ poll 900ms.
- Viết unit/integration test trong `crates/tft-core/tests/` kiểm chứng nhận diện ô có tướng, phân biệt 1-2-3 sao, parse cột Tộc/Hệ tiếng Việt, nhận diện khung Inspect và tính đúng danh sách ô lệch vị trí so với bài ghim.

**Write**
- Cập nhật `README.md` và `LAYOUT.md` phản ánh kiến trúc 2 cửa sổ, schema v3 và cơ chế Hybrid đọc bàn cờ.

**Exit criteria**: `cargo test` và `npm test` pass trên bộ test bàn cờ mới; chế độ Demo Mock và công cụ Chẩn đoán hiển thị đầy đủ số tướng trên bàn, cấp sao, Tộc/Hệ đọc được và Ghost Hex hướng dẫn vị trí trên `SpatialHudApp`.

---

### Feature 1: Full-window Comp Browser theo ảnh tham chiếu
**Goal**: Đưa màn tra cứu đội hình thành một workspace desktop rộng, giúp người chơi lọc/chọn bài và xem đội hình, trang bị, tộc hệ, chỉ số của bài trong cùng màn hình. Ảnh người dùng gửi là nguồn chuẩn cho bố cục; dùng dữ liệu TFT và asset đang có trong dự án.

**Decisions / boundary**
- Mặc định tái cấu trúc tab Đội hình hiện có trong `DockApp`; giữ `SpatialHudApp` là cửa sổ HUD riêng cho trong trận.
- Tái sử dụng `CatalogSummary`, `MetaComp`, `AssetIcon`, `catalogSelectors`, bài ghim, yêu thích, so sánh và team code hiện có; không thêm backend, dataset hay persistence mới.
- Bố cục mục tiêu: điều hướng trái, danh sách bài có thể lọc, vùng chi tiết bài được chọn, cột thông tin ngữ cảnh bên phải; ở viewport hẹp thì chuyển thành các vùng xếp dọc thay vì ép ba cột.
- User approved 2026-12-09: cửa sổ Dock chính mở rộng thành workspace này; `SpatialHudApp` vẫn là cửa sổ HUD riêng.

**Build**
- Tách/rework `src/features/comps/CompsTab.tsx` thành bố cục danh sách + chi tiết, dùng component nhỏ trong `src/features/comps/` khi ownership rõ; không viết lại advisor/data layer.
- Cập nhật `src/windows/DockApp.tsx` và tab/navigation để đưa workspace vào luồng desktop mà không làm mất Bàn cờ, Ghép đồ, Tra cứu, Tinh chỉnh hoặc HUD.
- Làm hoạt động các thao tác thuộc màn chính: tìm/lọc/xếp hạng bài, chọn bài để xem chi tiết, ghim/yêu thích, so sánh và sao chép team code/tóm tắt.

**Measure**
- Cập nhật `tests/ui.test.cjs` kiểm chứng danh sách, bộ lọc, lựa chọn bài, chi tiết và các thao tác hiện có.
- Chạy `npm test` và `npm run build`; chụp/đối chiếu cửa sổ Tauri với ảnh tham chiếu ở viewport desktop 1440x900 và 1280x720.

**Write**
- Cập nhật `LAYOUT.md` và README nếu trách nhiệm component hoặc cách mở workspace thay đổi.

**Exit criteria**: Màn tra cứu đội hình dùng được ở kích thước desktop, nội dung comp được chọn hiển thị cùng đội hình/đồ/tộc hệ, các thao tác tìm-lọc-ghim-so sánh-sao chép hoạt động; tab hiện có và HUD riêng vẫn dùng được; test/build pass và có đối chiếu Tauri ở hai viewport.

---

### Milestone 4: Real Windows TFT VN Fixture Verification & Release Packaging
**Build**
- Bổ sung công cụ lưu frame chụp chẩn đoán ẩn danh (tùy chọn của người dùng trong tab Tinh chỉnh) để thu mẫu ảnh thực tế 1080p/1440p từ TFT Client Tiếng Việt cho 3 tình huống: vòng chọn 3 Lõi, Shop roll, và bàn cờ pha chuẩn bị.
- Tinh chỉnh tọa độ mặc định trong `coords.rs` và ngưỡng màu thanh máu/cụm sao trong `board.rs` khớp với ảnh chụp client `TFTClient-Win64-Shipping.exe` thực tế và xử lý quy đổi DPI scaling (100%, 125%, 150%) trên Windows.
- Cập nhật `--self-test` trong `src-tauri/src/main.rs` và `scripts/build-windows.ps1` để kiểm tra trọn vẹn pipeline mới cho cả 2 gói `Portable` và `Setup`.

**Measure**
- Đánh giá độ chính xác trên bộ fixture screenshot trận thật TFT VN: đọc đúng Stage/Gold/Level >= 95%, khớp tên 5 ô Shop & 3 thẻ Lõi >= 90%, phát hiện đúng ô Hex có tướng ở pha chuẩn bị >= 90%.

**Write**
- Hoàn thiện ghi chú giới hạn thực tế, hướng dẫn căn chỉnh DPI/Borderless trong `README.md` và cập nhật bảng trạng thái `COACHINGTFT-SCOPE.md`.

**Exit criteria**: Toàn bộ test suite trên bộ fixture ảnh trận thật pass; workflow `.github/workflows/build-windows.yml` xuất thành công `TFT-Overlay-VN-Portable.exe` và `TFT-Overlay-VN-Setup.exe` vượt qua `--self-test`.

---

## 5. Risks and fallbacks

| Risk | Signal | Fallback |
| :--- | :--- | :--- |
| Lệch DPI Windows (125%/150%) làm cửa sổ `hud` lệch khỏi vùng `BitBlt` vật lý | Khung `debug_boxes` vẽ trên `hud` không trùng khít vị trí chữ trong game | Quy đổi thống nhất `TftWindowRect` (physical pixels) qua `window.scale_factor()` trước khi set vị trí/kích thước hoặc dùng trực tiếp `PhysicalPosition` + `PhysicalSize` của Tauri và kiểm chứng bằng chế độ `debug_boxes`. |
| Phối cảnh sân đấu / skin sàn đấu làm nhiễu bộ phát hiện thanh máu và cấp sao trên 28 ô Hex | Chẩn đoán bàn cờ báo nhận nhầm ô trống hoặc bỏ sót tướng ở hàng đầu/cuối | Chỉ neo theo mẫu hình học thanh máu xanh lá/vàng chuẩn của đồng minh (không phụ thuộc màu nền sàn đấu), cho phép căn chỉnh 2 mốc góc bàn cờ trong tab Tinh chỉnh và giữ định danh tướng tin cậy từ `trait_panel` + `inspect_panel`. |
| Hiệu ứng giao tranh che khuất giữa màn hình làm đọc nhầm Lõi hoặc bàn cờ | Kết quả bàn cờ nhảy loạn khi tướng di chuyển đánh nhau | Đóng băng `BoardState` ngay khi hết pha chuẩn bị (dựa theo biến động vị trí thanh máu/nhịp vòng) và giữ điều kiện chỉ xuất `augments` khi khớp danh mục Lõi với ngưỡng điểm `>= 0.65`. |
| Không tải được ảnh icon từ DataDragon/CommunityDragon khi mất mạng hoặc đổi URL CDN | Thẻ `<img>` báo `onError` trên WebView | Component `AssetIcon` tự động chuyển tức thì sang khung viền màu bậc giá tiền + monogram tên tướng/trang bị tiếng Việt, không bao giờ làm vỡ bố cục HUD. |

---

## 6. Deviations

<!-- Dated, user-approved changes to this plan: `- YYYY-MM-DD: change, reason`. The sections above are never rewritten to record progress. -->

- 2026-12-09: Thêm Feature 1 trước Milestone 4 theo yêu cầu ưu tiên UI comp browser; user duyệt workspace rộng trong Dock và giữ HUD thành cửa sổ riêng.
