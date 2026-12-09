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
├── .github/workflows/build-windows.yml        CI workflow building Portable and Setup `.exe`, embeds the public Riot Proxy URL from Actions variables
├── workers/riot-proxy/                        Cloudflare Worker that keeps `RIOT_API_KEY` server-side and proxies account, league, spectator, and match-history requests
├── public/fonts/                              Self-hosted Inter Variable `.woff2` (Vietnamese, Latin, Latin-ext; CSP `'self'`)
├── crates/tft-core/
│   ├── data/tft_vi_set19.json                 Bundled Set 19 `vi_VN` dataset (schema v3, DataDragon icons, 53 comps)
│   ├── models/                                Embedded PP-OCRv5 mobile det/rec ONNX + dict
│   ├── src/{types,coords,board,ocr}.rs        Domain types (`PlayerIdentity`, `LobbyPlayer`), built-in 16:9 HUD/8-player `inspect_panel`/hex rects, Hybrid Board CV, PaddleOCR
│   ├── src/{live_api,riot_api,data,advisor}.rs  Live API `:2999` (`riotId` & `lobby_players`), LCU lockfile & Riot REST API (direct key or `TFT_RIOT_PROXY_URL`), catalog/sync, advisors
│   ├── src/{mock_reader,persistence,lib}.rs   Test fixture reader, atomic JSON IO, crate exports
│   └── tests/                                 Rust unit/integration/OCR/latency tests and 1080p/sync fixtures
├── src-tauri/
│   ├── tauri.conf.json, capabilities/         2-window config (1360x680 desktop `overlay` workspace + full-client `hud`) and IPC perms
│   └── src/{main,lib,win_overlay,state_cache}.rs  Self-test, Live-only AppState/IPC cmds (`set_riot_player`, `sync_riot_player`, `get_match_history`, `refresh_match_history`, `sync_dataset`), Win32 BitBlt + no-activate HUD, ticket cache
├── src/
│   ├── {main,App,coords,types,styles}.tsx/.ts/.css  Window router (`?window=hud|dock`), standard 16:9 anchors (`defaultInspectPanelRect`), `PlayerIdentity`/`LobbyPlayer` types, CONTROL tokens & `@font-face`
│   ├── lib/{dataState,matchStats}.ts          7-state `DataStatus` normalizer, `resolveOpponentScouting`, honest 5-part `deriveDecisionRecommendations`, and tactics.tools `computeTacticsStats` aggregator
│   ├── components/ui/{AssetIcon,StatusPrimitives,GameCards,TacticalBoardCards,ControlPrimitives}.tsx  Hook-free `AssetIcon` fallback and 14 CONTROL primitives
│   ├── windows/{SpatialHudApp,DockApp}.tsx    Full-client transparent spatial HUD (3 Augments, 5 Shop, Ghost Hexes, 8-player wireframe) and Live-only CONTROL desktop workspace shell (`LIVE OVERLAY`, `COMP LIBRARY`)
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
| `tft-core` | `crates/tft-core/src/` | Schema v3 catalog/sync, Live API `:2999`, LCU lockfile + Official Riot Games API (`riot_api.rs`), built-in 16:9 coords, hashed OCR, 28-hex/9-bench CV, economy/shop/augment/board advisors | `oar-ocr`, `image`, `reqwest` |
| `win_overlay` | `src-tauri/src/win_overlay.rs` | Finds `TFTClient-Win64-Shipping.exe`, captures foreground `BitBlt`, syncs non-activating `hud` bounds | `windows` Win32 GDI/UI |
| `state_cache` | `src-tauri/src/state_cache.rs` | Drops stale in-flight poll frames via generation tickets | `tft-core` |
| `tft-overlay-lib` | `src-tauri/src/lib.rs` | Live-only 900ms poll loop, built-in 16:9 `HudCalibration::default()`, 4-tier Riot player identity merge (`LiveClientApi -> LcuLockfile -> RiotApi -> PinnedDefault`), 2-window sync, tray/hotkeys, IPC commands | `tft-core`, `tauri` |
| `CONTROL Foundation & DataState` | `src/styles.css`, `src/lib/dataState.ts`, `src/components/ui/` | Self-hosted Inter Variable, 60/30/10 CONTROL tokens, `PlayerIdentity` & `lobbyPlayers` normalization, 7-state `DataStatus`, honest 5-part decision derivation, 14 accessible UI primitives + hook-free `AssetIcon` | `react`, `lucide-react`, `OverlaySnapshot` |
| `Spatial HUD & Live Overlay` | `src/windows/`, `src/features/{hud,live}/` | Transparent click-through `hud` (Augments/Shop/Ghost-Hex/8-player wireframe); `overlay` hosts `LIVE OVERLAY` (`01 — BOARD`, `02 — STATISTICS`, `03 — DECISION SUPPORT`), `COMP LIBRARY`, and Riot ID/API header panel | `react`, `@tauri-apps/api`, `dataState` |
| `Comp Library & Tools` | `src/features/{comps,items}/`, `src/{BoardBuilder,PivotFinder}.tsx` | Master-detail comp browser + `Cập nhật Patch`, structural `CompareComps`, `PinnedCompCard`, `ReferenceTab`, shared manual `ItemsTab`, `PivotFinder`, and 7x4 `BoardBuilder` | `CatalogSummary`, `MetaComp`, `ControlPrimitives` |
| `Riot Proxy` | `workers/riot-proxy/`, `crates/tft-core/src/riot_api.rs`, `.github/workflows/build-windows.yml` | Server-side Riot token storage, rate-limited REST proxy, optional compile-time/runtime URL so Windows builds work without a locally entered API key | Cloudflare Workers secret `RIOT_API_KEY`, `TFT_RIOT_PROXY_URL` |

**Flows**
- Poll & Identity: `lib.rs:spawn_polling_loop` → `win_overlay` + `RiotLiveApiClient::poll` + `detect_lcu_player` + synced `RiotApiClient` profile (fallback `tducn#2111` / `vn2`) → `scan_board_and_bench_cv` + `TftOcrEngine::scan_live_frame` → `build_board_state` → `StateCache::publish` → `sync_spatial_hud` + `emit("overlay:snapshot")` → `SpatialHudApp` & `DockApp` → `dataState::normalizeSnapshot` + `deriveDecisionRecommendations`.
- Riot Sync / Pin / Patch Sync: `DockApp` → `lib.rs:{set_riot_player,sync_riot_player,pin_comp,sync_dataset}` → `riot_api::RiotApiClient::sync_player` / `advisor::*` / `data::sync_latest_dataset`.
- Riot API Proxy: Windows workflow embeds public `TFT_RIOT_PROXY_URL` → `RiotApiClient` uses `/v1/player` and `/v1/matches` when no local key is configured → Worker applies limits and adds server-held `RIOT_API_KEY` to Riot requests.

## Database

No database. Bundled `crates/tft-core/data/tft_vi_set19.json` (schema v3 with `iconUrl`); runtime JSON/PNG in `%LOCALAPPDATA%/tft-overlay-vn/{dataset_vi.json,riot_player.json,match_history_cache.json,captures/*.png}` (`api_key` stored locally in `riot_player.json` and never serialized back in `OverlaySnapshot`); WebView `localStorage` for favorites (`tft_overlay_favorite_comps_v1`), manual opponent notes (`tft_overlay_opponents_v1`), 8-player scouted boards (`tft_overlay_lobby_boards_v1`), and custom boards (`tft-overlay-boards-v1-set-*`).

## Logic

- **Dataset v3 & Team Code**: Validates schema v3 (`https://` icons, 55 recipes) and encodes `02...TFTSet19` → `crates/tft-core/src/data.rs:{TftDataset::validate,encode_team_planner_code}`
- **Riot Player Identification & Official Riot Games API**: 4-tier priority (`LiveClientApi -> LcuLockfile -> RiotApi -> PinnedDefault tducn#2111/vn2`), LCU lockfile Basic-auth reader, and `account-v1` + `tft-league-v1` + `spectator-tft-v5` client → `crates/tft-core/src/riot_api.rs:{parse_riot_id,detect_lcu_player,RiotApiClient::sync_player}`, `crates/tft-core/src/live_api.rs:RiotLiveApiClient::poll`
- **Fuzzy match & sync**: Diacritic-stripped matching and DataDragon + TFTAcademy sync preserving/updating icon URLs → `crates/tft-core/src/data.rs:{best_fuzzy_match,sync_latest_dataset}`
- **Built-in 16:9 HUD/Board coords & non-occluding anchors**: Fixed standard 1920x1080 normalized rects (13 OCR crops including 8-player right-side `inspect_panel` + 28 hexes + 9 bench slots) placing spatial badges outside OCR/CV scan boxes → `crates/tft-core/src/types.rs:default_inspect_panel`, `crates/tft-core/src/coords.rs:NormalizedRect::adjusted`, `src/coords.ts:{defaultInspectPanelRect,augmentOverlayStyle,shopOverlayStyle,boardHexOverlayStyle}`
- **Hybrid Board CV & OCR**: Detects framed allied HP bars + 1-3 star clusters, parses Trait Tracker & Inspect OCR, and evaluates positioning diffs → `crates/tft-core/src/board.rs:{detect_slot_unit,build_board_state,evaluate_board_positioning}`, `crates/tft-core/src/ocr.rs:TftOcrEngine::scan_live_frame`
- **DataStatus, Lobby Merging & Decision Support**: Normalizes `OverlaySnapshot` into 7 explicit states, merges real `lobbyPlayers` with manual scouting notes, enforces `--` for unknown numbers, and derives 5-part tactical cards without fabricating DPS or win rates → `src/lib/dataState.ts:{resolvePlayerIdentity,resolveOpponentScouting,resolveGlobalStatus,normalizeSnapshot,deriveDecisionRecommendations}`
- **Advisors**: Economy tempo, pinned-comp shop buy flags, augment tier/synergy, comp suggestions ranked first by recognized roster and active traits → `crates/tft-core/src/advisor.rs:{advise_economy,annotate_shop,annotate_augments,suggest_comps}`; match details in `src/features/comps/CompsTab.tsx`; manual pivot ranker in `src/PivotFinder.tsx`.
- **Composition comparison**: Pure structural diff by champion API ID, normalized item/augment labels, unique-core trait counts and catalog breakpoints → `src/features/comps/compare.ts:compareCompositions`; selector and side-by-side UI → `src/features/comps/CompareComps.tsx`.
