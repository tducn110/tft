# TFT Overlay VN — Overwolf GEP Bridge

Plugin Overwolf nhỏ forward game events (GEP) của Teamfight Tactics vào app
TFT Overlay VN qua `http://127.0.0.1:39393/gep`. Khi bridge chạy, app ưu tiên
dữ liệu GEP hơn OCR/live API cho shop, board, bench, augments, vitals và lobby —
kông cần nhận diện ảnh nên không bị lỗi font/catalog như OCR.

## Cài đặt

1. Cài Overwolf client và bật chế độ developer:
   Settings → General → bật **Developer options** (hoặc dùng Overwolf beta/dev
   client có sẵn "Load unpacked app").
2. Load unpacked app: chọn thư mục `workers/overwolf-tft-bridge` (chứa
   `manifest.json`). Một số client yêu cầu app được đăng ký trên Overwolf
   developer portal trước — với app cá nhân chưa publish, dùng tính năng
   "Load unpacked" trong phần developer settings.
3. Mở app TFT Overlay VN trước (để endpoint `127.0.0.1:39393` lắng nghe), rồi
   vào trận TFT như bình thường. Plugin tự `setRequiredFeatures` và bắt đầu POST.
4. Kiểm tra: app nhận snapshot khi `GET http://127.0.0.1:39393/gep` trả 200 và
   shop/board cập nhật ngay cả khi OCR tắt hoặc sai tên tướng.

## Ghi chú

- Game id: `28164` (TFT live). Nếu chơi PBE (`28162`), thêm vào
  `game_targeting.game_ids` và `game_events` trong `manifest.json`.
- `background.js` merge mọi info update vào `state` rồi POST toàn bộ mỗi ~150ms
  sau thay đổi + heartbeat 1.5s. Rust side (`src-tauri/src/gep_server.rs`,
  `crates/tft-core/src/gep.rs`) parse `{ "snapshot": { "<feature>": { "<key>": ... } } }`.
- Feature đã subscribe: `store`, `board`, `bench`, `carousel`, `augments`, `me`,
  `match_info`, `roster`, `game_flow`. Cố ý bỏ `match_stats` (payload lớn, trùng
  dữ liệu board/bench đã có).
- Augment: Riot ToS hạn chế hiển thị dữ liệu augment từ GEP trong app bên thứ
  ba — app owner đã chấp nhận rủi ro này; mọi dữ liệu khác (shop/board/vitals)
  là dữ liệu trận đấu thông thường.
- Console của plugin: mở background page trong Overwolf developer tools để xem
  log `[gep-bridge]`.
