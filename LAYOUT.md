<!-- trustmebro -->
<!-- Contract: keep the first line exactly `<!-- trustmebro -->`; the hooks ignore files without it. Format version: tmb:format=1. -->
# Project layout

Map of the code: where things are, what they do, how they connect. **Rule: when a change adds, moves or removes a folder, component, table or piece of logic, update this file in the same commit.** One line per entry; point to files, don't paste code.

Last updated: 2026-12-09.

## Overview

TFT Overlay VN is a local Live-only Tauri desktop workspace plus a separate in-game Windows HUD (Rust, Tauri v2, embedded PP-OCRv5 `oar-ocr`, React 19 + Tailwind v4, CONTROL 60/30/10 Design System) for Vietnamese TFT Set 19. `src-tauri` always boots in Live mode with built-in standard 16:9 TFT coordinates (no manual calibration UI or Demo mode), polls Riot Live Client API (`127.0.0.1:2999`), LCU lockfile, Official Riot Games API (`account-v1`, `tft-league-v1`, `spectator-tft-v5`, defaulting to `tducn#2111` on `vn2`), and foreground Win32 `BitBlt` frames every 900ms, runs hashed region OCR + 28-hex/9-bench CV + advisors in `crates/tft-core`, and drives the full-client click-through `hud` plus the decorated `overlay` shell separated into `LIVE OVERLAY` (`01 — BOARD`, `02 — STATISTICS`, `03 — DECISION SUPPORT`) and `COMP LIBRARY`.

## Folder tree

```
tft/
├── Cargo.toml, package.json, vite.config.ts   Workspace and Vite/React/Tailwind manifests
├── README.md, COACHINGTFT-SCOPE.md            Architecture, limits, and CoachingTFT scope map
├── docs/CONTROL_HCI_DESIGN.md                 CONTROL Design System HCI audit, 7-state DataStatus contract, and IA blueprint
├── docs/OVERLAY_RUNTIME_AUDIT_2026-12-09.md   Full runtime audit & fix ledger (Overlay/HUD/Capture/OCR/Proxy/8-Player/Items/DSS)
├── docs/OCR_LINEAR_CALIBRATION_2026-12-09.md  Linear height-anchored OCR/CV equations, fullscreen-only empirical table & Mermaid charts
├── .github/workflows/build-windows.yml        CI workflow building Portable and Setup `.exe`, embeds the public Riot Proxy URL from Actions variables
├── workers/riot-proxy/                        Cloudflare Worker that keeps `RIOT_API_KEY` server-side and proxies account, league, spectator, and match-history requests
├── public/fonts/                              Self-hosted Inter Variable `.woff2` (Vietnamese, Latin, Latin-ext; CSP `'self'`)
├── crates/tft-core/
│   ├── data/tft_vi_set19.json                 Bundled Set 19 `vi_VN` dataset (schema v3, DataDragon icons, 53 comps)
│   ├── models/                                Embedded PP-OCRv5 mobile det/rec ONNX + dict
│   ├── src/{types,coords,ocr}.rs              Domain types (`SlotIdentity`, `HexMatchStatus`, `PlayerIdentity`, `LobbyPlayer`), built-in 16:9 HUD/8-player `inspect_panel`/hex/item-bench rects, linear height-anchored projection (`HudAnchor`, `crop_region_anchored`), PaddleOCR with DirectML/CUDA VRAM partitioning (`plan_vram_profile`, `detect_hardware_gpu`) + safe CPU fallback & fast augment-only pass (`scan_augments_fast`)
│   ├── src/board/{mod,cv,parsers,identity,positioning}.rs  Modular Board Reconstruction: HP/star/item-bench/augment-modal CV (`detect_augment_modal_cv`), OCR parsers, multi-signal per-hex identity engine (`ShopBuyTrack`, `DragMoveTrack`, `CursorInspect`, `TraitSolver`, `HexVisualClassifier`), 4-state positioning diff
│   ├── src/{live_api,riot_api,data,advisor}.rs  Live API `:2999`, LCU lockfile & Riot REST API (`fetch_account_v1` & `build_sync_result` shared helpers), catalog/sync, advisors
│   ├── src/{mock_reader,persistence,lib}.rs   Test fixture reader, atomic JSON IO, crate exports
│   └── tests/                                 Rust unit/integration/OCR/latency tests and 1080p/sync fixtures
├── src-tauri/
│   ├── tauri.conf.json, capabilities/         2-window config (1360x680 desktop `overlay` workspace + full-client `hud`) and IPC perms
│   └── src/{main,lib,window_manager,riot_state,win_overlay,state_cache}.rs  Self-test, Live-only AppState/IPC cmds, 2-window/tray/hotkey lifecycle (`window_manager`), Riot config/identity merge (`riot_state`), Win32 BitBlt + WDA + passive cursor (`win_overlay`), ticket cache
├── src/
│   ├── {main,App,coords,types,styles}.tsx/.ts/.css  Window router (`?window=hud|dock`), linear height-anchored projection (`projectAnchoredRect`, `defaultInspectPanelRect`), `PlayerIdentity`/`LobbyPlayer` types, CONTROL tokens & `@font-face`
│   ├── lib/{dataState,matchStats}.ts          7-state `DataStatus` normalizer, `resolveOpponentScouting`, honest 5-part `deriveDecisionRecommendations`, and tactics.tools `computeTacticsStats` aggregator
│   ├── components/ui/{AssetIcon,StatusPrimitives,GameCards,TacticalBoardCards,ControlPrimitives}.tsx  Hook-free `AssetIcon` fallback and 14 CONTROL primitives
│   ├── windows/{SpatialHudApp,DockApp}.tsx    Full-client `HWND_TOPMOST` transparent spatial HUD (always-on Mini Live Pill, 3 Augments, 5 Shop, 4-state Ghost Hexes, 8-player wireframe) and Live-only CONTROL desktop workspace shell (`LIVE OVERLAY`, `COMP LIBRARY`)
│   ├── features/hud/LiveHudStrip.tsx          Isolated drag region, Riot ID/API (`tducn#2111 · VN2`) config panel, window toolbar, context switcher, scrollable `LiveTelemetryPanel`
│   ├── features/live/{BoardWorkspace,StatisticsWorkspace,DecisionWorkspace,MatchHistoryPanel}.tsx  `01 — BOARD`, `02 — STATISTICS` (4 sub-tabs incl. live `lobbyPlayers` & round-stamped scouting), `03 — DECISION SUPPORT`, `04 — LỊCH SỬ ĐẤU` (tactics.tools analytics & 8-player lobbies)
│   ├── features/comps/{CompsTab,CompareComps,PinnedCompCard,ReferenceTab,catalogSelectors,compare}.tsx/.ts  Comp Library browser, comparison, detail, catalog reference, selectors
│   ├── features/items/ItemsTab.tsx            Manual component bag & craftable item recipes
│   └── {PivotFinder,BoardBuilder}.tsx         Live-OCR + seen-in-match pivot ranker and custom 7x4 portrait board editor (inline confirmations)
├── scripts/                                   Dataset v3 builder, ONNX model fetchers, Windows NSIS packager (reads local proxy URL from ignored `.tmb/secrets.env`)
└── tests/{ui,compare,dataState,matchStats,riotProxy}.test.cjs  Node SSR & logic tests for CONTROL DockApp, Riot API/proxy, MatchHistory/tactics.tools stats, 8-player CompareComps, Live-OCR PivotFinder, SpatialHudCanvas, BoardBuilder, ReferenceTab
```

## Components

| Component | Path | Does | Depends on |
| :--- | :--- | :--- | :--- |
| `tft-core` | `crates/tft-core/src/` | Schema v3 catalog/sync, Live API `:2999`, LCU lockfile + Official Riot Games API (`riot_api.rs`), linear height-anchored coords, DirectML/CUDA VRAM-partitioned OCR + CPU fallback, 28-hex/9-bench CV, advisors | `oar-ocr`, `ort`, `image`, `reqwest` |
| `win_overlay` | `src-tauri/src/win_overlay.rs` | Finds fullscreen/borderless `TFTClient-Win64-Shipping.exe` (`is_fullscreen_rect`), excludes app windows via `WDA_EXCLUDEFROMCAPTURE`, reads passive cursor (`GetCursorPos`), captures foreground `BitBlt`, syncs `HWND_TOPMOST` non-activating `hud` bounds | `windows` Win32 GDI/UI |
| `window_manager` | `src-tauri/src/window_manager.rs` | Manages 2-window visibility (`overlays_hidden`), click-through + `alwaysOnTop` (F9), `F8` fast augment wake-up, tray menu, global shortcuts, and `overlay-runtime.log` | `tauri`, `win_overlay` |
| `riot_state` | `src-tauri/src/riot_state.rs` | Persists Riot player config/match cache and merges 4-tier player identity (`blank_player_identity`) + OCR right-sidebar `(name, hp)` into `lobby_players` | `tft-core` |
| `state_cache` | `src-tauri/src/state_cache.rs` | Drops stale in-flight poll frames via generation tickets | `tft-core` |
| `tft-overlay-lib` | `src-tauri/src/lib.rs` | Live-only 900ms poll loop, built-in 16:9 `HudCalibration::default()`, 4-tier Riot player identity merge (`LiveClientApi -> LcuLockfile -> RiotApi -> PinnedDefault`), 2-window sync, tray/hotkeys, IPC commands | `tft-core`, `tauri` |
| `CONTROL Foundation & DataState` | `src/styles.css`, `src/lib/dataState.ts`, `src/components/ui/` | Self-hosted Inter Variable, 60/30/10 CONTROL tokens, `PlayerIdentity` & `lobbyPlayers` normalization, 7-state `DataStatus`, honest 5-part decision derivation, 14 accessible UI primitives + hook-free `AssetIcon` | `react`, `lucide-react`, `OverlaySnapshot` |
| `Spatial HUD & Live Overlay` | `src/windows/`, `src/features/{hud,live}/` | Transparent click-through `hud` (Augments/Shop/Ghost-Hex/8-player wireframe); `overlay` hosts `LIVE OVERLAY` (`01 — BOARD`, `02 — STATISTICS`, `03 — DECISION SUPPORT`), `COMP LIBRARY`, and Riot ID/API header panel | `react`, `@tauri-apps/api`, `dataState` |
| `Comp Library & Tools` | `src/features/{comps,items}/`, `src/{BoardBuilder,PivotFinder}.tsx` | Master-detail comp browser + `Cập nhật Patch`, structural `CompareComps`, `PinnedCompCard`, `ReferenceTab`, shared manual `ItemsTab`, `PivotFinder`, and 7x4 `BoardBuilder` | `CatalogSummary`, `MetaComp`, `ControlPrimitives` |
| `Riot Proxy` | `workers/riot-proxy/`, `crates/tft-core/src/riot_api.rs`, `.github/workflows/build-windows.yml` | Server-side Riot token storage, rate-limited REST proxy, built-in default public URL (`DEFAULT_RIOT_PROXY_URL`) + CI `/health` gate so Windows downloads work out of the box | Cloudflare Workers secret `RIOT_API_KEY`, `TFT_RIOT_PROXY_URL` |

**Flows**
- Poll & Identity: `lib.rs:spawn_polling_loop` → `win_overlay` + `RiotLiveApiClient::poll` + `detect_lcu_player` + synced `RiotApiClient` profile (fallback `tducn#2111` / `vn2`) → `scan_board_and_bench_cv` + `TftOcrEngine::scan_live_frame` → `build_board_state` → `StateCache::publish` → `sync_spatial_hud` + `emit("overlay:snapshot")` → `SpatialHudApp` & `DockApp` → `dataState::normalizeSnapshot` + `deriveDecisionRecommendations`.
- Riot Sync / Pin / Patch Sync: `DockApp` → `lib.rs:{set_riot_player,sync_riot_player,pin_comp,sync_dataset}` → `riot_api::RiotApiClient::sync_player` / `advisor::*` / `data::sync_latest_dataset`.
- Riot API Proxy: Windows workflow embeds public `TFT_RIOT_PROXY_URL` → `RiotApiClient` uses `/v1/player` and `/v1/matches` when no local key is configured → Worker applies limits and adds server-held `RIOT_API_KEY` to Riot requests.

## Database

No database. Bundled `crates/tft-core/data/tft_vi_set19.json` (schema v3 with `iconUrl`); runtime JSON/PNG in `%LOCALAPPDATA%/tft-overlay-vn/{dataset_vi.json,riot_player.json,match_history_cache.json,captures/*.png}` (`api_key` stored locally in `riot_player.json` and never serialized back in `OverlaySnapshot`); WebView `localStorage` for favorites (`tft_overlay_favorite_comps_v1`), manual opponent notes (`tft_overlay_opponents_v1`), 8-player scouted boards (`tft_overlay_lobby_boards_v1`), and custom boards (`tft-overlay-boards-v1-set-*`).

## Logic

- **Dataset v3 & Team Code**: Validates schema v3 (`https://` icons, 55 recipes) and encodes `02...TFTSet19` → `crates/tft-core/src/data.rs:{TftDataset::validate,encode_team_planner_code}`
- **Riot Player Identification & Official Riot Games API**: 4-tier priority (`LiveClientApi -> LcuLockfile -> RiotApi -> PinnedDefault tducn#2111/vn2`), LCU lockfile Basic-auth reader, and `account-v1` + `tft-league-v1` + `spectator-tft-v5` client → `crates/tft-core/src/riot_api.rs:{parse_riot_id,detect_lcu_player,RiotApiClient::sync_player}`, `crates/tft-core/src/live_api.rs:RiotLiveApiClient::poll`
- **Fuzzy match & OCR numeric/stage parsing**: Diacritic-stripped OCR-weighted edit distance (`clean_shop_champion_text`, `ocr_similarity_score`), border-noise/XP-fraction safe `parse_uint_text`, space-fallback `parse_stage_text`, and DataDragon + TFTAcademy sync preserving/updating icon URLs → `crates/tft-core/src/data.rs:{best_fuzzy_match,ocr_similarity_score,sync_latest_dataset}`, `crates/tft-core/src/ocr.rs:{parse_uint_text,parse_stage_text}`
- **Linear Height-Anchored HUD/Board coords, Fullscreen Guard & non-occluding anchors**: Built-in 1920x1080 normalized rects projected linearly by height (`scale = H / 1080`) with `HudAnchor::{Center,Left,Right}` across fullscreen aspect ratios (16:9, 16:10, 4:3, 21:9), Windows monitor-rect check rejecting non-fullscreen clients (`is_fullscreen_rect`), and spatial badges outside OCR/CV scan boxes (calibration report: `docs/OCR_LINEAR_CALIBRATION_2026-12-09.md`) → `crates/tft-core/src/types.rs:{default_inspect_panel,default_item_bench_slots}`, `crates/tft-core/src/coords.rs:{HudAnchor,NormalizedRect::to_pixel_rect_anchored,crop_region_anchored}`, `src-tauri/src/win_overlay.rs:is_fullscreen_rect`, `src/coords.ts:{projectAnchoredRect,defaultInspectPanelRect,defaultItemBenchSlotRect,augmentOverlayStyle,shopOverlayStyle,boardHexOverlayStyle}`
- **GPU VRAM Partitioning & Safe CPU Fallback**: Enumerates DXGI hardware GPUs on Windows (`detect_hardware_gpu`), skips software/WARP and `<1536 MiB` adapters, budgets `384–2048 MiB` VRAM + `1x4`–`4x16` batches via `plan_vram_profile` (`TFT_OCR_DEVICE`, `TFT_OCR_VRAM_MB` overrides), configures DirectML/CUDA ORT sessions, and falls back transparently to CPU if GPU EP initialization fails → `crates/tft-core/src/ocr.rs:{plan_vram_profile,build_ocr_pipeline,TftOcrEngine::new}`
- **Modular Board CV, Multi-Signal Per-Hex Identity & Real-Time Augment Fast-Path**: Detects green/teal AND Colorblind amber HP bars + 1-3 star clusters + 10 item bench slots + Silver/Gold/Prismatic 3-card augment modal (`detect_augment_modal_cv`, `board/cv.rs`), fuzzy-tolerant Trait/Item OCR + HP<=150 sidebar parsing (`board/parsers.rs`), binds champion identity onto individual hexes/bench slots with transition preservation, 1★->2★ auto-upgrade & income-tick/double shop buys (`board/identity.rs`), emits 4-state positioning markers (`board/positioning.rs`), falls back to `estimated_round` on OCR miss, and runs adaptive `350ms/650ms` + `Notify` wake-up augment-only OCR (`scan_augments_fast`) → `crates/tft-core/src/board/`, `crates/tft-core/src/ocr.rs:TftOcrEngine::scan_augments_fast`, `src-tauri/src/lib.rs:poll_once_state`
- **DataStatus, Lobby Merging, Match Stats & Decision Support**: Normalizes `OverlaySnapshot` into 7 explicit states, skips corrupt placements outside `1..=8` in `computeTacticsStats`, elevates `wrong_unit` markers to `high` priority in `deriveDecisionRecommendations`, and searches comps diacritic-insensitively → `src/lib/dataState.ts:{resolvePlayerIdentity,resolveOpponentScouting,resolveGlobalStatus,normalizeSnapshot,deriveDecisionRecommendations}`, `src/lib/matchStats.ts:computeTacticsStats`, `src/features/comps/catalogSelectors.ts:filterMetaComps`
- **Advisors**: Economy tempo aware of 1/2/3-cost Reroll target levels (`reroll_target_level`), pinned-comp shop buy flags, augment tier/synergy, comp suggestions ranked by roster, active traits, and `observed_items` → `crates/tft-core/src/advisor.rs:{advise_economy,annotate_shop,annotate_augments,suggest_comps}`; match details in `src/features/comps/CompsTab.tsx`; active-trait & observed-item pivot ranker in `src/PivotFinder.tsx`.
- **Composition comparison**: Pure structural diff by champion API ID, normalized item/augment labels, unique-core trait counts and catalog breakpoints → `src/features/comps/compare.ts:compareCompositions`; selector and side-by-side UI → `src/features/comps/CompareComps.tsx`.
