# TFT Overlay VN — Runtime audit (2026-12-09)

Baseline: main `7a92d72e4bdfb0d137528ffe40910f9e67525c1a`. Reports: HUD does not actually work; dock overlaps OCR; 200 ms OCR; Windows download lacks Riot API proxy; Ghost Hex/F9/hide do not work; opponent and item scan and decision support incomplete.

| ID | Priority | Finding | Status / next step |
|---|---|---|---|
| OVL-01 | P0 | win_overlay.rs::capture_client_rect reads screen DC; lib.rs::spawn_polling_loop auto-positioned dock inside game; self foreground allowed capture. | Patched: remove automatic dock position and require game foreground. Still validate capture with HUD/other windows; evaluate user-selected Windows Graphics Capture and reject occluded frames. |
| OVL-02 | P0 | sync_spatial_hud tied HUD to dock visibility and pinned comp rather than drawable content; window errors ignored. | Patched: explicit hide intent, drawable-content gate, log errors, debug-frame button. Actual HUD remains unverified. |
| OVL-03 | P0 | SpatialHudApp subscribed after initial snapshot; Ghost Hex requires pinned comp, positioning, boardGuide and no augment modal. board.rs::evaluate_board_positioning counts occupancy, not champion identity. | Patched: subscribe first, match visibility to drawable markers. Correct champion identity and geometry open; occupancy is not verified identity. |
| OVL-04 | P0 | F9 toggles dock mouse click-through, not Ghost Hex; registration and callback errors invisible in GUI. | Patched: persistent local diagnostics. Test hotkey and tray recovery on Windows. |
| OVL-05 | P0 | Hide, tray and close relied on dock visibility without explicit user intent. | Patched: shared hide intent. Test show/hide/close/minimize/alt-tab and polling races. |
| OCR-01 | P1 | ocr.rs::scan_live_frame crops/hashes ten base regions twice on augment rounds. Poll interval 900 ms; local API poll may block before capture. | Patched: only three augment regions in second pass. Benchmark p50/p95 capture/preprocess/inference/CV/API/merge/render separately; decouple clocks and optimize numerical ROIs after baseline. No measured speedup. |
| OCR-02 | P1 | board.rs reads health bars, occupancy/stars and trait/inspect text, no per-hex champion identity. Same-round stale occupancy/traits can be retained. | Open: source/confidence/time, unknown vs empty, labelled real VN screenshots. |
| OCR-03 | P1 | BoardState and LiveGameState have no observed item inventory; DockApp uses manual bagComponents; comp items are template data. | Open: separate observed items from template; offline icon matching and post-game analysis. |
| API-01 | P0 | Published v0.3.0 (d5c9f771) predates proxy commit c18f3dd2. Current CI injects variable TFT_RIOT_PROXY_URL; saved API key takes precedence; blank input cannot clear it. Health only validates configured secret, not Riot permissions. | Patched: tagged-release proxy health/config gate. Open: verify Worker and upstream approved key, explicit proxy mode, clean install, user-authorized new release. Never bypass spectator 403. |
| SCT-01 | P1 | DockApp::stampOpponentBoard manually attaches inspect/traits and unions names; no board-owner verification, match isolation, freshness or complete observations. Riot policy does not approve live opponent champion tracking. | Open: official post-match API and offline replay analysis; no live opponent tracking. |
| DSS-01 | P1 | advisor.rs + dataState.ts::deriveDecisionRecommendations duplicate rules and rely on incomplete data (XP, items, reliable unit identity). | Open: single rule owner, evidence/freshness and abstention, static pre-game references and post-game learning. Riot policy restricts dynamic in-match prescriptions. |
| SYS-01 | P0 | --self-test and OCR fixtures are synthetic; UI tests render static markup. Main CI run 48262797801 succeeded; this is not a live game test. | Open: real Windows/WebView2/HWND validation; policy review. |

## Verification checklist (not executed)
- Fresh portable/setup: confirm SHA256 and source commit; proxy without personal key; account/league/matches and correct 403 handling.
- Borderless/windowed: toggle new ScanSearch debug icon in dock, return focus to game, check HUD geometry and click-through. Test actual DPI, second monitor, resize, alt-tab and minimize.
- Inspect %LOCALAPPDATA%/tft-overlay-vn/overlay-runtime.log for position/size/show/hide/F9 failures and WebView console for IPC errors.
- F9 toggles dock mouse click-through only; separate Ghost Hex control. Ctrl+Shift+T, eye icon, tray and close hide both. Confirm no spontaneous reappearance.
- Compare actual capture with source game pixels; validate OCR/CV for stage/gold/level/shop/augment; benchmark cold/warm/changed regions, missing API and no game.
- Verify unknown vs empty, stale frame and state lifecycle; use recorded screenshots/replays for items, opponents and post-game decisions.

## Limits
Device offline; container cannot resolve GitHub; source read via GitHub connector. Main tree inventoried, targeted runtime/packaging/state/diagnostic files inspected, not a line-by-line review of all source/data/assets. No local or Windows build, live game, or public proxy verification in this audit. All patches are review candidates, no merge/tag/deployment.
Official policy: https://developer.riotgames.com/docs/tft
Capture reference: https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/screen-capture
