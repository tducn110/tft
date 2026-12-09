<!-- trustmebro -->
<!-- Contract: keep the first line exactly `<!-- trustmebro -->`; the hooks ignore files without it. Format version: tmb:format=1. -->
# Project layout

Map of the code: where things are, what they do, how they connect. **Rule: when a change adds, moves or removes a folder, component, table or piece of logic, update this file in the same commit.** One line per entry; point to files, don't paste code.

Last updated: 2026-12-09.

## Overview

TFT Overlay VN: Tauri v2 desktop app (Rust) with a Dock workspace and a transparent in-game HUD, React 19 UI, local-only (no database).
Each tick: capture the TFT window, project height-anchored ROIs, run PP-OCRv5 (`oar-ocr`/ONNX) plus board CV, fuse into `Observation<T>` in `MatchSession`, publish `OverlaySnapshot` to React.

## Folder tree

```
tft/
├── Cargo.toml, package.json, vite.config.ts   Workspace and Vite/React/Tailwind manifests
├── docs/                                      Audits and design notes (runtime audit, linear OCR calibration, CONTROL design)
├── .github/workflows/build-windows.yml        CI: Windows Portable and Setup `.exe`, embeds the public Riot Proxy URL
├── workers/riot-proxy/                        Cloudflare Worker holding `RIOT_API_KEY` server-side
├── scripts/                                   Dataset builder, ONNX fetchers, NSIS packager, replay compare
├── crates/tft-core/                           Platform-independent core (tests/, examples/{replay_frame,eval_metrics}.rs)
│   ├── data/tft_vi_set19.json                 Bundled Set 19 `vi_VN` catalog (schema v3)
│   ├── models/                                Embedded PP-OCRv5 mobile det/rec ONNX + Latin dict
│   └── src/
│       ├── lib.rs, coords.rs                  Exports; height-anchored projection (1080p reference)
│       ├── types/                             Domain types: player, live, board, advice, hud (`HudCalibration`), catalog
│       ├── tuning.rs                          `Tuning`: runtime thresholds, `data_dir()/tuning.json`, clamped
│       ├── observation.rs                     `Observation<T>`, status/TTL decay, `MatchPhase`, `SceneKind`, `BoardOwner`
│       ├── calibration/                       mod (groups), template, layout (`ResolvedLayout`), matching (NCC), calibrator, store
│       ├── ocr/                               mod (`TftOcrEngine`), scan (`scan_*`), hardware, cache, crop, routing, parse, catalog
│       ├── board/                             mod (board state), cv, parsers, identity/ (mod, reconcile), positioning, tests
│       ├── riot_api/                          mod (consts, proxy URL), types, platform, lcu, parse, client/ (mod, proxy)
│       ├── data/                              mod (`TftCatalog`), validate, fuzzy (OCR matching), sync/ (Data Dragon sync + guides)
│       ├── advisor/                           mod, economy, annotate (shop/augments), comps
│       └── live_api, diagnostics, mock_reader, persistence (.rs)
├── src-tauri/src/                             Tauri app (lib.rs holds `AppState` and `run()`)
│   ├── poll.rs, frame_scan/, workers.rs      `poll_once_state` fusion; capture + recognition (`scan_frame`, types); Live API worker, polling loop
│   ├── commands.rs, riot_sync.rs, diagnostics.rs  Tauri commands by feature; Riot sync; OCR diagnostics
│   ├── match_session/, riot_state.rs, state_cache.rs  Lifecycle (mod), fusion, ocr_plan; Riot config/merge; stale-frame guard
│   └── win_overlay.rs, window_manager.rs, main.rs  Win32 capture/overlay; windows, tray, hotkeys; entry and `--self-test`
├── src/                                       React: App, coords.ts, types.ts, styles.css, BoardBuilder, PivotFinder
│   ├── lib/{dataState,matchStats}.ts          `DataStatus` normalizer, decision cards, tactics stats
│   ├── components/ui/                         CONTROL design-system primitives
│   ├── windows/{DockApp,SpatialHudApp}.tsx    Dock workspace; transparent spatial HUD
│   └── features/{hud,live,comps,items}/       HUD strip, live workspaces, comp library, item recipes
└── tests/*.test.cjs                           Node tests for UI, data state, stats, compare, Riot proxy
```

## Components

| Component | Path | Does | Depends on |
| :--- | :--- | :--- | :--- |
| `tft-core` | `crates/tft-core/src/` | Catalog, OCR, board CV, calibration, observation contract, Riot clients, advisors | `oar-ocr`, `image`, `reqwest` |
| OCR engine | `crates/tft-core/src/ocr/` | CRNN fast path with DBNet fallback, fingerprint cache, GPU/CPU session planning | `calibration`, `tuning` |
| Calibration | `crates/tft-core/src/calibration/` | `ResolvedLayout` single source of ROI coordinates; NCC anchor matching, locked per resolution | `coords`, `tuning` |
| `tft-overlay-lib` | `src-tauri/src/` | Poll loop, session fusion, Tauri commands, Win32 capture and windows | `tft-core` |
| `MatchSession` | `src-tauri/src/match_session/` | Match boundary, Temporal Guard, TTL fusion, phase-based OCR plan, round timer countdown | `tft-core` |
| React frontend | `src/` | Dock and HUD rendering from `OverlaySnapshot`; per-field `DataStatus` | Tauri IPC |
| Riot Proxy | `workers/riot-proxy/`, `crates/tft-core/src/riot_api/` | Server-held key; account, league, spectator, match history | CI variable |

**Flows**
- Poll: `workers.rs:spawn_polling_loop` → `poll.rs:poll_once_state` → `poll_with_capture` (nguồn chụp tiêm được cho test) → `frame_scan/mod.rs:scan_window` → `win_overlay::capture_client_rect_reused` → `is_usable_game_frame` → `VisualCalibrator` → `TftOcrEngine::scan_*` + board CV → `MatchSession::fuse_observations` → `StateCache::publish` → `lib.rs:publish_snapshot` → React.
- Live API: `workers.rs:spawn_live_api_worker` (500 ms, `:2999`) → `latest_live_api` with age → `fresh_live_poll` drops snapshots older than `Tuning.live_api_max_age_ms`.
- Riot sync: Dock → `riot_sync.rs` commands → `riot_api::client::RiotApiClient` → `riot_state::merge_player_identity`.

## Database

No database. Bundled `crates/tft-core/data/tft_vi_set19.json`; runtime JSON/PNG in `%LOCALAPPDATA%/tft-overlay-vn/` (`dataset_vi.json`, `riot_player.json`, `match_history_cache.json`, `tuning.json`, `anchors/`).

## Logic

- Runtime thresholds (TTL, Temporal Guard, OCR confidence, cache tolerance, frame guard, HUD offset): `crates/tft-core/src/tuning.rs:Tuning`.
- Observation status and TTL decay: `observation.rs:Observation::carry_forward`; fusion and 2-frame guard: `match_session/fusion.rs:fuse_observations`.
- Match boundary (game id, clock rewind, 2-frame stage reset, disconnect): `match_session/mod.rs:detect_new_match`.
- Phase-based OCR scheduling (heavy panels at round boundaries only): `match_session/ocr_plan.rs:plan_live_ocr_phase`.
- Round timer countdown from the last read: `match_session/mod.rs:MatchSession::round_timer_secs`.
- Blank-crop skip, tolerant cache, cross-slot cache: `ocr/cache.rs`; DBNet fallback decision: `ocr/routing.rs:single_line_needs_dbnet_fallback`.
- Height-anchored ROI projection: `coords.rs`; resolved ROIs and locked layout: `calibration/layout.rs`, `calibrator.rs:resolve_locked`.
- Board CV, per-hex identity, swap tracking, board ownership: `board/cv.rs`, `board/identity.rs`, `board/mod.rs`.
- GPU/VRAM partitioning: `ocr/hardware.rs:plan_vram_profile`.
- Lobby field-level merge and self-HP fallback: `riot_state.rs:merge_lobby_rosters`, `match_session/fusion.rs:resolve_self_hp`.
- Advisors (economy, shop buy flags, augments, comps): `advisor/` (`economy.rs`, `annotate.rs`, `comps.rs`); Riot identity priority: `riot_state.rs:merge_player_identity`.
- Frontend status derivation per field: `src/lib/dataState.ts`; comp comparison: `src/features/comps/compare.ts`.
- Diagnostic bundle (raw frame, ROI crops, JSON reports): `diagnostics.rs:write_diagnostic_bundle`.
