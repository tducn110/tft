# TFT Overlay VN (Rust + Tauri v2)

Overlay **Rust + Tauri v2** dành cho **TFT Client Tiếng Việt** trên Windows: một cửa sổ HUD trong suốt + System Tray, OCR chạy local, không AI API và không đọc bộ nhớ/inject vào game. Chưa kiểm chứng cùng Riot Vanguard trên Windows; cách lấy dữ liệu này không bảo đảm ứng dụng được Riot chấp thuận.

## Tham khảo mã nguồn mở (MIT)

Dự án tham khảo các mẫu triển khai từ GitHub:
- **Mattbusel/tft-synapse**: Cơ chế đọc Riot Live Client Data API (`127.0.0.1:2999`), Win32 `BitBlt`, `MockReader` test offline, và `EconomyAdvisor` / `ShopAdvisor`.
- **HamieXD/tft-ai-coach**: Cấu hình Tauri v2 transparent click-through HUD (`F9` / `Ctrl+Shift+T`), capabilities và schema đồng bộ tier-list từ TFTAcademy.
- **jfd02/TFT-OCR-BOT**: Bộ tọa độ HUD TFT chuẩn hóa (Stage, Gold, Level, 5 ô Shop) theo tỷ lệ 16:9.

## Tính năng cốt lõi

- **Kiến trúc 2 cửa sổ Tauri v2 (desktop workspace + Spatial HUD)**:
  - **`hud` (Full-Client Spatial Canvas)**: Phủ khít vùng hiển thị của `TFTClient-Win64-Shipping.exe`, luôn xuyên chuột 100% và gắn cờ Win32 `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` để không bao giờ chặn click hay cướp focus của game. Đính trực tiếp thẻ Hạng + Độ hợp bài + Tóm tắt công dụng ngay dưới **3 thẻ Lõi nâng cấp**, huy hiệu **MUA** kèm avatar ngay trên **5 ô Shop**, vòng **Ghost Hex** hướng dẫn xếp vị trí tướng trên 28 ô bàn cờ, và khung dây `debug_boxes` căn chỉnh trực tiếp. Mọi nhãn không gian đều đặt ngoài hộp crop để không tự che vùng chụp `BitBlt` ở frame kế tiếp.
  - **`overlay` (desktop workspace)**: Cửa sổ Tauri có title bar, mở mặc định ở 1360×680 với điều hướng bên trái và Comp Browser ba vùng (danh sách, chi tiết, thông tin theo trận). Dùng icon thật từ Riot DataDragon (`schemaVersion = 3`); hỗ trợ thu gọn thành thanh `56px`, bật/tắt xuyên chuột (`F9`) và ẩn/hiện đồng thời cả 2 cửa sổ (`Ctrl+Shift+T`).
- **Thuần Local (Live Client API + PaddleOCR nhúng + Hybrid Board CV)**:
  - Poll `https://127.0.0.1:2999/liveclientdata/allgamedata` (fallback `http://`).
  - Chụp vùng cửa sổ TFT qua Win32 `BitBlt`, nhận diện chữ/số tiếng Việt bằng **PaddleOCR PP-OCRv5 (`oar-ocr` + `latin_pp-ocrv5_mobile_rec`)** nhúng trực tiếp vào binary qua `include_bytes!`, kèm cache hash FNV-1a từng vùng để bỏ qua frame không đổi.
  - **Nhận diện Bàn cờ & Hàng chờ theo hướng Hybrid (`crates/tft-core/src/board.rs`)**: Phát hiện thanh máu đồng minh có khung viền và phân loại cụm sao (1-3 sao) trên **28 ô Hex bàn cờ + 9 ô hàng chờ**, kết hợp `PP-OCRv5` đọc cột **Tộc/Hệ bên trái** và khung **Soi tướng (Inspect)** bên phải khi click phải vào tướng để theo dõi đội hình trên sân và báo ô chủ lực còn trống so với bài đang ghim.
  - Polling nền sở hữu capture/OCR/CV; lệnh UI đọc snapshot đã lưu. Frame đang xử lý bị loại khi người dùng đổi Live/Demo, bước Demo hoặc calibration. Khi TFT không ở foreground và overlay không được focus, bỏ capture và tự ẩn `hud` để tránh đọc/vẽ nhầm lên desktop.
- **Gợi ý theo thời gian thực**:
  - Kinh tế & nhịp đẩy cấp/roll (mốc lợi tức 10–50 vàng, tỷ lệ roll tướng 1–5 vàng theo cấp).
  - Tự nhận diện **3 ô Lõi nâng cấp** qua OCR + chấm hạng (`S/A/B/C`) theo TFTAcademy và độ hợp bài đang ghim, hiển thị trực tiếp kèm icon và 2 dòng mô tả công dụng ngay dưới từng thẻ Lõi trong game; không hiển thị winrate/placement Lõi trong trận.
  - Đề xuất tối đa 3 bài trong **53 đội hình Meta Set 19**. Thứ tự ưu tiên dựa trên tộc/hệ đủ mốc ở cột trái và tướng đã nhận diện trên sân hoặc hàng chờ. Shop và Lõi bổ sung điểm khi các bài khớp đội hiện tại ngang nhau. Soi tướng để overlay đọc tên tướng mà phần quét ô chỉ nhận diện được vị trí và cấp sao. Ghim bài để xem bàn cờ avatar 7×4, điều kiện mở khóa tướng, nút copy **Team Code (`02...TFTSet19`)** và nhãn **MUA** trên cửa hàng.
  - **So sánh hai đội hình**: chọn hai bài trong catalog và đối chiếu core chung/riêng, đồ trên tướng trùng nhau, số lượng tộc/hệ và mốc kích hoạt, tướng giữ máu đầu trận, lõi, điều kiện mở khóa và vị trí board mẫu. Phần này chỉ so sánh cấu trúc, không giả vờ dự đoán matchup hoặc xác suất thắng.
  - Tính mảnh đồ bằng lưới icon trực quan (chọn các mảnh trong túi để xem ngay đồ ghép được và đồ chuẩn bài ghim) + công thức ghép đồ tiếng Việt.
  - Tab **Tinh chỉnh** bật/tắt khung dây OCR/CV trực tiếp lên màn hình game, căn offset/scale, nút **Chụp & đọc thử**, nút **Lưu ảnh mẫu** PNG cục bộ để căn chỉnh thực tế + chế độ **Demo Mock** tích hợp sẵn.

## Đóng gói 2 bản Windows qua GitHub Actions

Workflow [.github/workflows/build-windows.yml](.github/workflows/build-windows.yml) build tự động trên `windows-latest` ra 2 file trong artifact `tft-overlay-vn-windows`:
1. `TFT-Overlay-VN-Portable.exe`: Launcher NSIS chứa app, DLL DirectML/MSVC, model OCR và dữ liệu. Khi chạy, tự bung app/runtime vào `%LOCALAPPDATA%\tft-overlay-vn\portable\<payload-id>` rồi mở overlay, không cần quyền admin. Cần Windows x64 và WebView2 Runtime đã cài.
2. `TFT-Overlay-VN-Setup.exe`: Bản **cài đặt ứng dụng Desktop Windows (NSIS)** kèm WebView2 bootstrapper.

Hai gói được tạo bởi `scripts/build-windows.ps1`. Script kiểm tra DLL runtime, chạy OCR trên fixture nhúng bằng `--self-test` với binary release và launcher portable; trên GitHub Actions còn cài thử bộ Setup rồi chạy cùng self-test. `SHA256SUMS.txt` đi kèm để kiểm tra file tải xuống. Đây là kiểm tra khởi chạy/OCR, chưa chứng minh HUD, phím tắt và capture hoạt động trong game thật.

Portable vẫn dùng WebView2 của Windows; bootstrapper trong Setup cần Internet nếu máy chưa có WebView2. Không gọi một binary chưa qua build/test Windows là bản phát hành đã kiểm chứng.

## Riot API Proxy (tùy chọn)

Để bản Windows dùng hạng và lịch sử đấu mà không yêu cầu người chơi nhập API key, deploy Worker trong `workers/riot-proxy/`, đặt secret `RIOT_API_KEY` bằng Wrangler, rồi thêm GitHub Actions variable `TFT_RIOT_PROXY_URL` với URL Worker. Workflow Windows nhúng URL này vào binary; key Riot chỉ được lưu trong Cloudflare. Worker giới hạn lưu lượng công khai (20 đơn vị/phút trên mỗi Cloudflare location, `/v1/matches` tính 5 đơn vị) và tối đa 10 trận mỗi lần. Giới hạn Cloudflare là xấp xỉ theo location; không thay thế quota Riot.

```bash
cd workers/riot-proxy
npx wrangler login
npx wrangler deploy
npx wrangler secret put RIOT_API_KEY
```

Sau deploy, thêm URL Worker vào `Settings → Secrets and variables → Actions → Variables`. Bản đang chạy tại `https://tft-overlay-vn-riot-proxy.tft-overlay-vn.workers.dev`; URL cùng credentials nằm trong `.tmb/secrets.env` local (mode `600`, bị Git ignore, không được đưa lên repo). `scripts/build-windows.ps1` chỉ đọc `TFT_RIOT_PROXY_URL` từ file local, còn CI đọc Actions variable. API key cá nhân đã nhập vẫn được lưu cục bộ và được ưu tiên dùng trực tiếp.

## Kiểm thử local trên Linux / Windows

```bash
# Tải & kiểm tra SHA-256 3 file model PP-OCRv5 (chỉ cần chạy lần đầu nếu chưa có)
./scripts/fetch-models.sh

# Chạy toàn bộ unit test Rust (Live API parser, MockReader, Advisor, Fuzzy Match Tiếng Việt, PaddleOCR)
cargo test -p tft-core

# Build thử frontend React + TypeScript
npm ci
npm test
npm run build
```

Để build trực tiếp trên máy Windows (đã cài Rust MSVC, Node.js, WebView2):

```powershell
./scripts/build-windows.ps1
```

## Giới hạn kiểm chứng và chính sách Riot

- Fixture OCR là ảnh tổng hợp 1080p, chưa phải screenshot trận TFT VN thực tế. Kiểm tra React bằng server renderer xác minh nội dung và thứ tự hooks khi khởi tạo/ghim bài, không thay thế kiểm tra WebView2.
- Thiếu số liệu thì hiển thị `--`, không mặc định 100 máu/cấp 1/0 vàng. Round dùng chữ OCR đọc được, không dùng lịch ước lượng từ game time để đưa khuyến nghị. Lõi tự quét theo round của frame hiện tại; vẫn có nút quét thủ công.
- Tên trùng nhau như hai biến thể Akali hoặc một số Lõi không đủ để gán ID bằng OCR chữ; giữ tên thô và bỏ gợi ý dựa trên ID/hạng chưa xác định. Team Planner chỉ xuất mã khi tối đa 10 tướng khác nhau có mã hợp lệ.
- `Sync Patch` giữ roster/metadata của set đang bundle, kiểm tra toàn bộ dữ liệu trước khi thay cache, và báo lỗi khi nguồn thiếu hoặc roster đổi. Khi thêm tướng/đổi set, cần tái tạo dataset bằng `scripts/build-tft-data.py`. Calibration và dataset được ghi qua file tạm rồi thay thế; lỗi lưu được báo về UI.
- Sync kiểm tra bốn phản hồi Data Dragon có cùng phiên bản khai báo và hiển thị phiên bản đó trên overlay. Danh sách Lõi theo bài giữ đủ lựa chọn nguồn, gồm cả Lõi có hạng chưa có mô tả trong Data Dragon. Cache schema cũ được giữ trên đĩa và app tự dùng bundle mới. Thống kê đội hình chưa có bằng chứng về patch và đội hình nguồn sẽ không hiển thị.
- Set 19 có 55 công thức từ 10 mảnh, gồm 16 ấn ghép được. Công thức lấy theo ID ở Tactics.tools và đối chiếu với TFTClimb. Cấp tối thiểu của 11 tướng lấy từ dữ liệu Set 19 của Tactics.tools và đối chiếu với Mobalytics. [Tactics.tools](https://tactics.tools/info/items) · [TFTClimb](https://www.tftclimb.com/en/cheatsheet/tft-emblems) · [Mobalytics](https://mobalytics.gg/tft/unlocks)
- Bảng tỷ lệ cấp 1–11 đối chiếu [TFTAcademy Set 19](https://tftacademy.com/tools/tables/shop-odds) và [TFT Flow](https://tftflow.com/tables/set19/shop-odds-pool-size-xp-table) ngày 08/12/2026. Không tìm thấy tài liệu chính thức xác nhận đầy đủ bảng này. Đây là tỷ lệ theo bậc tham khảo; advisor dùng kinh tế cơ bản, chưa tính thay đổi do Lõi/mở khóa và không tính xác suất ra riêng từng tướng.
- Chưa có bằng chứng Riot phê duyệt ứng dụng hoặc Vanguard không chặn nó. [Chính sách TFT của Riot](https://developer.riotgames.com/docs/tft#general-teamfight-tactics-policy) hạn chế gợi ý thay đổi theo trạng thái trận và chỉ dẫn hành động tức thời. Các tính năng gợi ý roll/level, đề xuất bài và nhãn MUA/NÊN CHỌN hiện tại cần được đối chiếu với Riot trước khi sử dụng/phân phối; không chỉ riêng cách capture hoặc việc ẩn winrate Lõi.
- Overlay desktop cần game ở Borderless/Windowed. Tọa độ OCR, mã Team Planner và số liệu Live Client API chưa được kiểm chứng trên client TFT Windows thực tế.
