<!-- trustmebro -->
<!-- Contract: keep the first line exactly `<!-- trustmebro -->`; the hooks ignore files without it. Format version: tmb:format=1. -->
# Project layout

Map of the code: where things are, what they do, how they connect. **Rule: when a change adds, moves or removes a folder, component, table or piece of logic, update this file in the same commit.** One line per entry; point to files, don't paste code.

Last updated: 2026-12-09.

## Overview

TFT Overlay VN is a local two-window Windows HUD (Rust, Tauri v2, embedded PP-OCRv5 `oar-ocr`, React 19 + Tailwind v4) for Vietnamese TFT Set 19. `src-tauri` polls Riot Live Client API (`127.0.0.1:2999`) and foreground Win32 `BitBlt` frames every 900ms, runs hashed region OCR + 28-hex/9-bench CV + advisors in `crates/tft-core`, and drives both the full-client click-through `hud` spatial canvas and the Hextech `overlay` control dock.

## Folder tree

```
tft/
├── Cargo.toml, package.json, vite.config.ts   Workspace and Vite/React/Tailwind manifests
├── README.md, COACHINGTFT-SCOPE.md            Architecture, limits, and CoachingTFT scope map
├── .github/workflows/build-windows.yml        CI workflow building Portable and Setup `.exe`
├── crates/tft-core/
│   ├── data/tft_vi_set19.json                 Bundled Set 19 `vi_VN` dataset (schema v3, DataDragon icons, 53 comps)
│   ├── models/                                Embedded PP-OCRv5 mobile det/rec ONNX + dict
│   ├── src/{types,coords,board,ocr}.rs        Domain types, 16:9 HUD/hex rects, Hybrid Board CV, PaddleOCR
│   ├── src/{live_api,data,advisor}.rs         Live API `:2999`, catalog/sync, economy/shop/augment/board advisors
│   ├── src/{mock_reader,persistence,lib}.rs   4-stage Set 19 mock scenarios, atomic JSON IO, crate exports
│   └── tests/                                 Rust unit/integration/OCR/latency tests and 1080p/sync fixtures
├── src-tauri/
│   ├── tauri.conf.json, capabilities/         2-window config (`overlay` dock + full-client `hud`) and IPC perms
│   └── src/{main,lib,win_overlay,state_cache}.rs  Self-test, AppState/17 IPC cmds/tray, Win32 BitBlt + no-activate HUD, ticket cache
├── src/
│   ├── {main,App,coords,types,styles}.tsx/.ts/.css  Window router (`?window=hud|dock`), normalized CSS anchors, Hextech tokens
│   ├── windows/{SpatialHudApp,DockApp}.tsx    Full-client spatial HUD (3 Augments, 5 Shop, Ghost Hexes, wireframe) and Dock shell
│   ├── components/ui/AssetIcon.tsx            Hook-free DataDragon icon tile with cost-colored monogram fallback
│   ├── features/hud/LiveHudStrip.tsx          Top Pill, stats, economy, roll odds, board awareness, shop/augment strip
│   ├── features/comps/{CompsTab,CompareComps,PinnedCompCard,catalogSelectors,compare}.tsx/.ts  Icon comp browser, side-by-side composition comparison, pinned showcase, selectors
│   ├── features/{items/ItemsTab,calibrate/CalibrateTab}.tsx  Visual component bag/recipes, calibration/wireframe/diagnostics
│   └── {PivotFinder,BoardBuilder}.tsx         Manual pivot ranker and custom 7x4 portrait board editor
├── scripts/                                   Dataset v3 builder, ONNX model fetchers, Windows NSIS packager
└── tests/ui.test.cjs                          Node SSR tests for DockApp, SpatialHudCanvas, AssetIcon, BoardBuilder, PivotFinder
```

## Components

| Component | Path | Does | Depends on |
| :--- | :--- | :--- | :--- |
| `tft-core` | `crates/tft-core/src/` | Schema v3 catalog/sync, Live API, hashed OCR, 28-hex/9-bench CV, economy/shop/augment/board advisors | `oar-ocr`, `image`, `reqwest` |
| `win_overlay` | `src-tauri/src/win_overlay.rs` | Finds `TFTClient-Win64-Shipping.exe`, captures foreground `BitBlt`, syncs non-activating `hud` bounds | `windows` Win32 GDI/UI |
| `state_cache` | `src-tauri/src/state_cache.rs` | Drops stale in-flight poll frames via generation tickets | `tft-core` |
| `tft-overlay-lib` | `src-tauri/src/lib.rs` | 900ms poll loop, 2-window visibility/geometry sync, tray/hotkeys, caches, 17 Tauri commands | `tft-core`, `tauri` |
| `Spatial & Dock UI` | `src/windows/`, `src/features/` | Projects non-occluding Augment/Shop/Ghost-Hex overlays on `hud` and modular Hextech drawer on `overlay` | `react`, `@tauri-apps/api` |
| `Composition comparison` | `src/features/comps/{CompareComps,compare}.tsx/.ts` | Compares two catalog comps by core/early roster, itemization, trait breakpoints, augments, unlock hints, and reference board indices; does not predict matchup outcomes | `CatalogSummary`, `MetaComp` |

**Flows**
- Poll: `lib.rs:spawn_polling_loop` → `win_overlay` + `RiotLiveApiClient::poll` → `scan_board_and_bench_cv` + `TftOcrEngine::scan_live_frame` → `build_board_state` → `StateCache::publish` → `sync_spatial_hud` + `emit("overlay:snapshot")` → `SpatialHudApp` & `DockApp`.
- Pin/Sync/Capture: `DockApp` → `lib.rs:{pin_comp,sync_dataset,save_diagnostic_capture}` → `advisor::*` / `data::sync_latest_dataset` / PNG sample dump.

## Database

No database. Bundled `crates/tft-core/data/tft_vi_set19.json` (schema v3 with `iconUrl`); runtime JSON/PNG in `%LOCALAPPDATA%/tft-overlay-vn/{dataset_vi.json,calibration.json,captures/*.png}`; WebView `localStorage` for favorites, hidden widgets, and custom boards.

## Logic

- **Dataset v3 & Team Code**: Validates schema v3 (`https://` icons, 55 recipes) and encodes `02...TFTSet19` → `crates/tft-core/src/data.rs:{TftDataset::validate,encode_team_planner_code}`
- **Fuzzy match & sync**: Diacritic-stripped matching and DataDragon + TFTAcademy sync preserving/updating icon URLs → `crates/tft-core/src/data.rs:{best_fuzzy_match,sync_latest_dataset}`
- **HUD/Board coords & non-occluding anchors**: Scales 13 OCR rects + 28 hexes + 9 bench slots and places spatial badges outside OCR/CV scan boxes → `crates/tft-core/src/coords.rs:NormalizedRect::adjusted`, `src/coords.ts:{augmentOverlayStyle,shopOverlayStyle,boardHexOverlayStyle}`
- **Hybrid Board CV & OCR**: Detects framed allied HP bars + 1-3 star clusters, parses Trait Tracker & Inspect OCR, and evaluates positioning diffs → `crates/tft-core/src/board.rs:{detect_slot_unit,build_board_state,evaluate_board_positioning}`, `crates/tft-core/src/ocr.rs:TftOcrEngine::scan_live_frame`
- **Advisors**: Economy tempo, pinned-comp shop buy flags, augment tier/synergy, comp suggestions ranked first by recognized roster and active traits → `crates/tft-core/src/advisor.rs:{advise_economy,annotate_shop,annotate_augments,suggest_comps}`; match details in `src/features/comps/CompsTab.tsx`; manual pivot ranker in `src/PivotFinder.tsx`.

- **Composition comparison**: pure structural diff by champion API ID, normalized item/augment labels, unique-core trait counts and catalog breakpoints → `src/features/comps/compare.ts:compareCompositions`; selector and side-by-side UI → `src/features/comps/CompareComps.tsx`.
