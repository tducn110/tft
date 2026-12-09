# Design QA

- Reference: user screenshot supplied in chat (`/tmp/codex-clipboard-FmgyQR.png`), 710 × 520.
- Target implementation: Tauri `overlay` workspace, configured at 1360 × 680 and resizable.
- Code checks: `npm test` and `npm run build` passed.
- Native capture: blocked. Tauri compiled and launched, then Tao panicked while creating the Linux event loop; this session has no usable desktop display (`DISPLAY=:0`, no CUA native apps).
- Comparison at 1440 × 900 and 1280 × 720: not performed; no rendered Tauri capture is available.

final result: blocked
