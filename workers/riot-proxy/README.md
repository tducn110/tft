# TFT Overlay VN — Cloudflare Worker Riot Proxy

Proxy siêu nhẹ (không dependency) giữ bí mật `RIOT_API_KEY` phía server Cloudflare Workers để bản Windows `.exe` không bao giờ chứa API key (tuân thủ chính sách Riot Developer Portal) mà người dùng tải về vẫn xài ngay được hạng & lịch sử đấu `tft-match-v1`.

## Triển khai

```bash
cd workers/riot-proxy
npx wrangler login
npx wrangler deploy
npx wrangler secret put RIOT_API_KEY   # dán key RGAPI-... của bạn (Personal/Dev Key)
```

Sau khi deploy xong, Cloudflare trả về URL dạng:
`https://tft-overlay-vn-riot-proxy.<your-subdomain>.workers.dev`

## Gắn URL Proxy vào bản Windows `.exe` tự động

1. Vào GitHub repo -> **Settings -> Secrets and variables -> Actions -> Variables**.
2. Thêm biến `TFT_RIOT_PROXY_URL` = URL Worker vừa deploy (đây là URL công khai, không phải secret).
3. Từ bản release tiếp theo, `build-windows.yml` sẽ tự nạp `TFT_RIOT_PROXY_URL` vào file `.exe`; người dùng tải về chạy ngay không cần nhập API key.
4. Hoặc dán trực tiếp URL đó vào ô **Proxy URL** trong panel `tducn#2111 · VN2` trên app.

## Endpoints

- `GET /health` -> `{ ok: true, keyConfigured: true }`
- `GET /v1/player?riotId=tducn%232111&region=vn2` -> `{ account, league, spectatorStatus, spectator }`
- `GET /v1/matches?riotId=tducn%232111&region=vn2&count=10&exclude=VN2_...` -> `{ puuid, riotId, matchIds, matches, rateLimited }`
