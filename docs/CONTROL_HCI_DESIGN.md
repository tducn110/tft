# CONTROL Design System — HCI Audit, Data Contract & Architecture Blueprint

> Scope: Frontend HCI redesign of TFT Overlay VN (`src/`) to the **CONTROL** tactical intelligence design system (60% warm white / 30% obsidian black / 10% crimson red), preserving all Rust/Tauri v2 backend, IPC, OCR/CV, hotkey, and 2-window click-through contracts (`crates/tft-core/`, `src-tauri/`).

---

## 1. HCI Audit (Weeks 1–10)

All findings below are verified directly against current source files in `/home/pro/Downloads/tft`.

### 1.1 User-Centered Design & Context Mixing
- **Mixed in-game and offline contexts (`src/windows/DockApp.tsx:277-358`)**: Five flat tabs (`Đội hình`, `Bàn cờ`, `Ghép đồ`, `Tra cứu`, `Tinh chỉnh`) sit beneath an always-expanded `LiveHudStrip` inside a `400x540` default dock (`src-tauri/tauri.conf.json:18-19`). During a 30-second planning phase, players have to scroll past a tall HUD header just to inspect a comp or craft items; conversely, offline comp research is permanently burdened with live OCR telemetry strips (`CỬA HÀNG (OCR)`, `VÒNG/CẤP/VÀNG/MÁU`).
- **Missing live tactical workspaces**: There is no live 7x4 board inspection view (only a 1-line counter `BÀN CỜ: X tướng trên sân` in `src/features/hud/LiveHudStrip.tsx:222`), no structured live statistics view, and no unified Decision Support view explaining *why* to roll, level, save, stabilize, or pivot.

### 1.2 Human Cognition (Cognitive Load, Scanability, Recall vs. Recognition)
- **Sub-legible micro-typography**: Core tactical readouts use `7px`–`10px` font sizes across `LiveHudStrip.tsx` (`9px–10px`), `CompsTab.tsx` (`9px–11px`), `CompareComps.tsx` (`9px–10px`), `CalibrateTab.tsx` (`7px–10px`), and `SpatialHudApp.tsx` (`8px–10px`). Under time pressure in TFT, sub-11px text increases saccade duration and misreads.
- **Unstructured visual noise**: `LiveHudStrip.tsx:176-372` stacks KPI pills, economy advice, 5-cost roll odds, board summary, 5 shop cards, and 3 augment cards above the tab bar using 6 competing neon accents (amber, cyan, emerald, fuchsia, sky, indigo) with no primary-to-secondary visual hierarchy.
- **Recall over recognition**:
  - `src/BoardBuilder.tsx:243-267` forces selecting from a 94-entry `<select>` list rather than a scannable visual picker.
  - `src/features/items/ItemsTab.tsx:49-68` relies on manual component clicks with no clear visual indication that the bag is manual rather than OCR-captured.
  - `src/features/comps/CompsTab.tsx` mixes English and Vietnamese terms inconsistently (`Comps`, `Tier`, `Fast 8`, `Team Code`, `Sync Patch`, `Shop raw`, `Core chung`).

### 1.3 Interaction Design (Feedback, Recovery, Accidental Clicks, System Status)
- **Silently swallowed errors**:
  - `DockApp.tsx:254, 258, 270-272` and `CalibrateTab.tsx:342` use `.catch(() => {})` on `set_board_guide`, `set_source_mode`, `hide_overlay`, `scan_augments_now`, `step_mock_scenario`, and `set_debug_boxes` — users receive no feedback when an IPC call fails.
  - Clipboard copy failures in `DockApp.tsx:177-179, 188-190` fail silently.
- **Accidental clicks & cramped targets**:
  - `LiveHudStrip.tsx:70-161` places six `p-1` (`~20x20px`) action buttons (`BoardGuide`, `DebugBoxes`, `Demo/Live`, `F9`, `Collapse`, `Hide`) 4px apart directly inside `data-tauri-drag-region`. `Hide Overlay` sits adjacent to `Collapse`, risking accidental overlay dismissal mid-turn.
  - `CompsTab.tsx:213-233` uses `p-1` (`~20x20px`) Favorite and Pin buttons inside comp list cards.
- **Weak error recovery**: `ItemsTab.tsx:40-45` (`Xóa hết`) and `CalibrateTab.tsx:95-100` (`Mặc định`) execute immediately without undo or inline confirmation; `BoardBuilder.tsx:137` uses blocking `window.confirm()`.
- **Collapsed system status**: `LiveHudStrip.tsx:90-96` collapses Live API, PaddleOCR, window attachment, and disconnected state into a single text badge (`OCR Xms` / `LIVE API` / `CHỜ TFT`). Partial degradation (e.g., Live API delivering HP while OCR fails on Shop/Stage, or OCR returning cached data) is invisible.

### 1.4 Visual Hierarchy, Typography & Color
- **Heavy dark glassmorphism**: `src/styles.css:24-50` applies stacked dark translucent gradients, drop shadows, and glowing box-shadows (`SpatialHudApp.tsx:22, 66, 163`) that reduce figure-ground separation over colorful TFT arenas.
- **Unbundled font**: `src/styles.css:19` declares `"Inter"`, but no Inter font file is bundled or loaded; `src-tauri/tauri.conf.json:51` enforces `font-src 'self' data:`, so the app falls back to OS defaults (`Segoe UI` / system sans) with inconsistent metrics.
- **No reduced-motion support**: Neither `src/styles.css` nor components honor `prefers-reduced-motion` (`CalibrateTab.tsx:242` `animate-spin`, opacity/color transitions).

### 1.5 Accessibility (WCAG AA, Keyboard, Semantics)
- **Low-contrast text**: `text-slate-500` (`#64748b`) and low-opacity tints (`text-amber-200/80`, `text-cyan-200/75`) over dark translucent surfaces fall below WCAG AA 4.5:1 for small text.
- **Missing labels on icon-only controls**: `LiveHudStrip.tsx:106-160` and `PinnedCompCard.tsx:85-106` supply only `title` attributes, omitting `aria-label` and `aria-pressed` for assistive tech and keyboard testing.
- **Color-only status encoding**:
  - `LiveHudStrip.tsx:77-85` uses a bare colored dot (cyan/emerald/slate) for connection state.
  - `PinnedCompCard.tsx:283-285` uses a bare yellow dot to indicate an item holder.
  - `SpatialHudApp.tsx:63-68` distinguishes carry vs. non-carry target hexes mainly by border hue.
- **Focus & keyboard navigation**: Multiple inputs and buttons apply `focus:outline-none` without a high-contrast `focus-visible` ring (`CompsTab.tsx:124`, `ItemsTab.tsx:141`, `BoardBuilder.tsx:74`). `DockApp.tsx:277-283` lacks `role="tablist"` / `role="tab"` / `aria-selected`.

### 1.6 Duplicated Presentation Logic
- **7x4 staggered hex grid duplicated**: `PinnedCompCard.tsx:255-294` (`BoardPortraitGrid`) and `BoardBuilder.tsx:193-240` implement separate 28-cell staggered grids.
- **Calibration region list duplicated**: `SpatialHudApp.tsx:184-209` and `CalibrateTab.tsx:144-169` manually construct parallel arrays of stage/gold/level/trait/inspect/augment/shop/board boxes.
- **Shop & Augment cards duplicated**: `LiveHudStrip.tsx:298-371` and `SpatialHudApp.tsx:85-179` render divergent Shop/Augment templates.
- **Metric tiles duplicated**: `StatPill` (`LiveHudStrip.tsx:380`) and `InfoTile` (`CompsTab.tsx:371`) duplicate simple label/value tiles.
- **Unused props / redundant selectors**: `DockApp.tsx:136-137` computes and passes `pinnedTraits` and `pinnedUnlocks` to `CompsTab`, which ignores them (`CompsTab.tsx:63-64`) and recomputes `selectedTraits`/`selectedUnlocks` internally (`CompsTab.tsx:93-98`).
- **Latent suggestion rendering bug**: `CompsTab.tsx:351-359` uses an `if/else` chain (`matchedTraits` else `matchedOwnedUnits` else `matchedShopUnits`), dropping owned/shop match explanations whenever any trait matches — contradicting `tests/ui.test.cjs:139`.

### 1.7 Missing Data & Honesty Gaps
- **Hardcoded denominator**: `CompsTab.tsx:302` renders `${selectedComp.coreUnits.length} / 7` even when comps have 8–10 core units.
- **Unknown conflated with zero or empty**:
  - `CalibrateTab.tsx:221` displays `diag.boardHexCount ?? 0`, turning unknown into `0`.
  - `LiveHudStrip.tsx:315, 318` displays `"-"` for both an empty shop slot and an OCR failure where `rawText` was non-empty but unmatched.
- **No explicit data provenance**: Users cannot tell at a glance whether a value is live OCR, Riot Live API, Demo Mock (`MockReader`), cached/stale from a previous frame, uncertain (unmatched OCR text), or manually entered.

---

## 2. Data & OCR Presentation Contract

### 2.1 Four-Stage Pipeline Mapping

```
[1] RAW CAPTURE & API              [2] NORMALIZED GAME STATE        [3] DERIVED ANALYSIS               [4] UI PRESENTATION
──────────────────────────────     ────────────────────────────     ──────────────────────────────     ──────────────────────────────
Riot Live API (:2999)              LiveGameState (types.ts)         Backend OverlaySnapshot            src/lib/dataState.ts + UI
 - gameTime, currentGold,           - source: "live" | "mock"        - economy: EconomyAdvice           - Global + per-field DataStatus
   level, currentHealth             - connected, liveApiConnected    - rollOdds: RollOdds | null          (7 explicit states)
Win32 BitBlt + PP-OCRv5             - ocrActive, windowAttached      - suggestedComps[0..3]             - Unknown != 0 ("--")
 - 10 base crops (FNV-1a cache)     - windowSize, gameTimeSecs       - shop[].shouldBuy/reason          - Missing != empty
 - 3 augment crops (2-1/3-2/4-2     - round {stage, round}           - augments[].recommended/tier      - Zero fabricated combat/lobby
   or manual scan_augments_now)     - gold, hp, level (nullable)     - board.positioning (markers,        metrics
Board/Bench CV (board.rs)           - shop[0..5], augments[0..3]       matchedCount, misplacedIndices)  - Structured 5-part Decision
 - 28 hexes + 9 bench slots         - board: BoardState             Frontend (src/lib/dataState.ts)       Support cards
   (HP bar + 1-3 star pixels)       - ocrLatencyMs                   - deriveDecisionRecommendations()
MockReader (4 Set 19 scenarios)                                      - Normalize field provenance
```

### 2.2 Exact Backend Contract (`OverlaySnapshot` & `LiveGameState`)

Verified from `src/types.ts` and `crates/tft-core/src/types.rs` (note: top-level keys are `state` and `suggestedComps`, NOT `live` or `compSuggestions`; demo mode is `state.source === "mock"`, NOT `demoMode`).

| Field (`OverlaySnapshot`) | Type | Primary Source | Current Availability & Notes |
| :--- | :--- | :--- | :--- |
| `state.source` | `"live" \| "mock"` | AppState mode | `"mock"` cycles 4 hardcoded Set 19 scenarios (`mock_reader.rs`). |
| `state.connected` | `boolean` | `liveApiConnected \|\| ocrActive` | True if either Live API or OCR produced any valid signal (`lib.rs:288`). |
| `state.liveApiConnected` | `boolean` | `127.0.0.1:2999` | Live API is the **only** source of `hp` and `gameTimeSecs`. |
| `state.ocrActive` | `boolean` | `PP-OCRv5` + `board.rs` | True if stage/gold/level/shop/board/bench/traits/inspect read non-empty. |
| `state.windowAttached` / `windowSize` | `boolean` / `[w, h] \| null` | Win32 `find_tft_client_rect` | Requires TFT in Borderless or Windowed mode. |
| `state.round` | `{ stage: number; round: number }` | OCR `stage` only | Defaults to `{ stage: 0, round: 0 }` when unrecognized (`lib.rs:281`). Live API `estimated_round` is NOT forwarded. |
| `state.gold` / `state.level` | `number \| null` | OCR primary, Live API fallback | `null` when both OCR and Live API fail. |
| `state.hp` | `number \| null` | Live API only | Always `null` if Live API `:2999` is unavailable, even when OCR is active. |
| `state.shop` | `ShopSlotState[]` (len 5) | OCR `shop_slots[0..5]` + catalog fuzzy match | Has `rawText`, `matchedChampion`, `matchedApiName`, `iconUrl`, `cost`, `shouldBuy`, `highlightReason`. Unmatched non-empty `rawText` = `uncertain`. |
| `state.augments` | `AugmentChoiceState[]` (0 or 3) | OCR `augment_slots[0..3]` (stages 2-1/3-2/4-2 or manual scan) | Has `rawText`, `matchedAugment`, `iconUrl`, `tier`, `rarity`, `description`, `recommended`, `reason`. Empty outside augment rounds. |
| `state.board.occupiedHexes` | `OccupiedSlot[]` (`{ index, stars }`) | CV HP bar + star cluster (`board.rs`) | **Positions & star levels ONLY (0..27)**; cleared if `>14` hexes trigger (combat VFX guard). Carries forward previous frame within `same_round`. |
| `state.board.benchSlots` | `OccupiedSlot[]` (`{ index, stars }`) | CV HP bar + star cluster (`board.rs`) | **Slot index (0..8) & star levels ONLY**. |
| `state.board.observedTraits` | `ObservedTrait[]` (`{ id, name, count }`) | OCR `trait_panel` | Carries forward within `same_round` if current frame OCR is empty (`board.rs:220`). `count` can be `null`. |
| `state.board.inspectedUnit` | `InspectedUnit \| null` | OCR `inspect_panel` | Populated only while player right-clicks a champion in-game. |
| `state.board.knownUnits` | `InspectedUnit[]` | Merged from `inspectedUnit` + unique 1-breakpoint traits | Reset whenever `occupiedHexes`, `benchSlots`, or `observedTraits` change (`board.rs:230-236`). |
| `state.board.positioning` | `BoardPositioningAdvice \| null` | Derived (`advisor`/`board.rs`) | Present only when `connected && hp !== 0 && pinnedComp != null`. |
| `economy` | `EconomyAdvice` | Derived (`advisor.rs`) | `action: "save" \| "level_up" \| "roll" \| "stabilize"`, `actionLabel`, `reason`, `tempoNote`, `nextInterestThreshold`, `goldToInterest`. |
| `rollOdds` | `RollOdds \| null` | Derived from `state.level` | `null` when `state.level == null`. |
| `pinnedComp` / `suggestedComps` | `MetaComp \| null` / `CompSuggestion[]` | User pin / `suggest_comps(..., 3)` | Top 3 comps ranked by owned units + active traits > shop > augments > tier. |
| `catalog` (`CatalogSummary`) | Static/synced JSON v3 | Bundled Set 19 + Riot/TFTAcademy sync | 94 champions, 50 traits, 363 augments, 65 items (components + craftables), 53 comps (`stats` nullable). |

### 2.3 Explicitly NOT Available Today (Contract Gaps)
UI and Decision Support MUST treat these as unavailable (`missing` or `manual`), never infer or fabricate them:
1. **7-Opponent Lobby Scouting**: No opponent names, HP, levels, boards, traits, or contested copy counts exist in `LiveGameState` (`alive_players` in `LiveApiSnapshot` is not serialized to frontend).
2. **Per-Hex Champion Identity & Equipped Items on Live Board**: CV detects *presence and star count* on `occupiedHexes`/`benchSlots`, not which champion stands on which hex or which items they hold. Only `knownUnits` (inspected + unique-trait units) and `pinnedComp` target markers have champion identities.
3. **Live Item / Component Inventory**: Not read by OCR or Live API; only available via user manual entry (`bagComponents`).
4. **XP Progress, Roll Count, Win/Loss Streak, Combat DPS, Board Strength Score, Live Win/Top4 Probability**: Not collected or computed anywhere. (Live augment winrate/avg placement is also prohibited by Riot policy; `PLAN.md:16`.)
5. **Per-Field OCR Confidence & Backend Staleness Timestamp**: `LiveGameState` has no `confidence`, `stale`, or `statusMessage` fields. Staleness/failure must be derived at the frontend layer from `source`, `connected`, `windowAttached`, `ocrActive`, `liveApiConnected`, `round.stage === 0`, `rawText` vs. `matched*`, IPC error messages, and optional diagnostic timestamps.

### 2.4 Explicit UI Handling for All 7 `DataStatus` States

Every data-driven panel, tile, and recommendation card uses `DataStatus` from `src/lib/dataState.ts`. Status is ALWAYS encoded with **icon + short Vietnamese label + semantic color** (never color alone).

| `DataStatus` | Vietnamese Label | Trigger Condition (from real contract) | UI Presentation & Placeholder Rule |
| :--- | :--- | :--- | :--- |
| `recognized` | `Đã nhận diện` | `source === "live"` and field is non-null / matched in catalog (`gold != null`, `matchedChampion != null`, valid `round.stage > 0`). | Primary ink `#191719`, subtle success indicator `#477B5C`. Tabular numerals. |
| `uncertain` | `Chưa chắc chắn` | Non-empty OCR `rawText` failed catalog match (e.g., `slot.rawText !== "" && !slot.matchedChampion`), or `observedTrait.count === null`, or CV hex occupied without champion identity. | Warning token `#B27B28` + alert icon. Show raw OCR string or `"Ô có tướng (chưa rõ tên)"`; never guess a champion name. |
| `missing` | `Chưa có dữ liệu` | Field is `null` / `round.stage === 0` / empty live input while connected or disconnected, or feature not provided by OCR (e.g., opponent boards, XP). | Neutral muted ink + dashed border. Numeric display MUST be `--` (NEVER `0`). Empty collections explicitly state *"Chưa đọc được"* vs *"Trống (0)"*. |
| `stale` | `Dữ liệu cũ` | Snapshot age exceeds threshold (e.g., >5s without live update while `source === "live"`), or `windowAttached && !ocrActive` while retaining cached round state, or caller passes `stale: true`. | Warning token `#B27B28` + clock icon + explicit note *"Đang giữ khung trước / Chưa cập nhật mới"*. |
| `failed` | `Lỗi đọc` | IPC error (`statusMsg`), `diag && (!diag.engineReady \|\| !diag.windowFound)`, or `live` mode with `windowAttached && !connected`. | Error token `#C23838` + actionable recovery control (e.g., *"Kiểm tra OCR"*, *"Chuyển Demo"*, *"Thử lại"*). |
| `manual` | `Nhập thủ công` | User-entered state: component bag (`ItemsTab`), manual opponent scouting notes, `PivotFinder` selections, `BoardBuilder`. | Info token `#52779B` + edit icon. Clearly labeled as user input so it is never confused with OCR. |
| `demo` | `Dữ liệu mẫu` | `snapshot.state.source === "mock"`. | Info/neutral tactical badge (`DEMO`) visible in the header and workspace banners so mock scenarios are never mistaken for live match telemetry. |

---

## 3. New Information Architecture (CONTROL Design System)

### 3.1 Visual & Accessibility Foundation (60 / 30 / 10 CONTROL System)
- **60% White (Canvas & Surfaces)**: `--ctrl-bg: #F5F3F0`, `--ctrl-surface: #FFFFFF`, `--ctrl-surface-2: #EFEEEC`.
- **30% Black (Ink & Structure)**: `--ctrl-ink: #191719`, `--ctrl-ink-2: #29262A`, `--ctrl-border: #DEDADD`.
- **10% Crimson Red (Tactical Focus & Urgent Signal)**: `--ctrl-red: #B82035`, `--ctrl-red-hover: #A01B30`, `--ctrl-red-pressed: #821629`, `--ctrl-red-light: #FBEAEC`. Reserved for active workspace indicator, primary CTA, Shop `MUA` / Carry emphasis, and critical alerts (e.g., low HP stabilize).
- **Semantic Accents**: `--ctrl-success: #477B5C`, `--ctrl-warning: #B27B28`, `--ctrl-error: #C23838`, `--ctrl-info: #52779B`.
- **Typography**: Self-hosted **Inter Variable** (respecting `font-src 'self' data:` in `src-tauri/tauri.conf.json:51`) with full Vietnamese diacritics and `font-variant-numeric: tabular-nums` on all numeric metrics. Fixed scale: `20px/700` main heading, `16px/650` section heading, `14px/600` card title, `13px/400` body, `12px/400` secondary, `11px/500` metadata (no `<11px` body/label text in Dock).
- **Interaction & Accessibility Guardrails**: Minimum `28px–32px` hit targets for controls; `aria-label` + `aria-pressed` on all icon buttons; `role="tablist"`/`role="tab"`/`aria-selected` on navigation; high-contrast `focus-visible` crimson ring; `@media (prefers-reduced-motion: reduce)` disabling animations; drag region isolated from button clusters.

### 3.2 Top-Level Contexts & Spatial Window

```
┌────────────────────────────────────────────────────────────────────────────┐
│ CONTEXT SWITCHER:  [ LIVE OVERLAY ]   [ COMP LIBRARY ]   [ CALIBRATE ]     │
│ Window controls (outside drag region): BoardGuide | Debug | Demo/Live | F9 │
│                                        | Collapse | Hide                   │
├────────────────────────────────────────────────────────────────────────────┤
│ PERSISTENT LIVE COMMAND STRIP (visible in LIVE OVERLAY; compact in LIBRARY)│
│  [StatusBadge]  Vòng 3-2 · Cấp 6 · Vàng 46g (Mốc 50g -4) · Máu 76 HP       │
│  Economy CTA: "Tích thêm 4 vàng"   |  Quick Shop [5 slots]  | [3 Augments] │
├────────────────────────────────────────────────────────────────────────────┤
│ ACTIVE CONTEXT BODY:                                                       │
│  A. LIVE OVERLAY  ->  [ 01 — BOARD ]  [ 02 — STATISTICS ]  [ 03 — DECISION]│
│  B. COMP LIBRARY  ->  Browser | Compare | Pivot Finder | Board Builder |   │
│                       Catalog Reference (Champions/Traits/Augments/Items)  │
│  C. CALIBRATE     ->  Wireframe toggle, HUD visibility, 16:9 sliders,      │
│                       OCR diagnostics, PNG capture, Riot Patch Sync        │
└────────────────────────────────────────────────────────────────────────────┘
   + Preserved separate Tauri window: SpatialHudApp (?window=hud)
     100% transparent, click-through, non-occluding Augment/Shop/Ghost-Hex HUD
```

### 3.3 Live Overlay — Three Numbered Workspaces

1. **`01 — BOARD` (Default In-Match Workspace)**
   - **Visual Center**: Interactive 7x4 staggered hex grid (`BoardHexCell`) merging:
     - Live CV `occupiedHexes` (star badge `1★/2★/3★`, occupied state, misplaced-hex warning when outside pinned targets).
     - Pinned comp target positions (`board.positioning.markers` or `pinnedComp.coreUnits`) showing champion portrait (`AssetIcon`), cost bar, carry vs. frontline role tag, and target BiS items.
     - Explicit honesty cue when a hex is CV-occupied (`occupiedHexes`) without a confirmed unit identity vs. matched to `knownUnits` / pinned target.
   - **Bench Strip**: 9-slot bench row (`board.benchSlots`) showing occupied slots + star counts (explicitly labeled as CV star detection).
   - **Active Traits & Unit Intel Sidebar**: `observedTraits` with `TraitBadge` (breakpoint progress), `inspectedUnit` card (when right-clicked in-game), `knownUnits` list, and concise `board.positioning.summary`.
   - **Persistent Shop/Augment/Economy Strip** stays anchored above so players never lose gold, HP, level, shop buy highlights, or active augment recommendations while inspecting the board.

2. **`02 — STATISTICS` (Structured Tactical Subviews)**
   Four clean sub-tabs using `ControlTable` and honest provenance badges:
   - **Champions**: Table of observed (`knownUnits`), shop-offered (`state.shop`), and pinned-comp (`pinnedComp.coreUnits`) champions with cost, stars (if observed/target), traits, role (carry/frontline/early), BiS items, and status (`recognized` / `demo` / `missing`). No fabricated DPS or winrate.
   - **Traits**: Active `observedTraits` compared against catalog breakpoints (`TraitInfo.breakpoints`) and pinned comp target traits (showing current count, active tier, next breakpoint, or `uncertain` when OCR count is `null`).
   - **Items**: Reuses the manual Component Bag (`bagComponents`), craftable item list (prioritizing pinned BiS), and full item recipe search — explicitly badged `manual` (`Nhập thủ công`) so users know items are not OCR-read.
   - **Opponent Scouting**: Honest `missing` notice explaining that Riot Live API and OCR do not capture the 7 opponent boards, paired with an optional lightweight manual lobby tracker (7 opponent rows via `OpponentRow`: player slot/name, HP, level, key traits, contested flag, local session state — explicitly badged `manual` / `missing`).

3. **`03 — DECISION SUPPORT` (Actionable Recommendations)**
   - Displays structured `RecommendationCard` items derived purely by `deriveDecisionRecommendations(snapshot, pinnedComp, manualScouting?)` in `src/lib/dataState.ts`.
   - Supported actions: `Roll`, `Level up`, `Save gold`, `Stabilize`, `Pivot`, `Contest / Avoid`.
   - **Mandatory 5-part card structure**:
     1. **Suggested action** (action tag + concise title + priority)
     2. **Reasoning** (plain Vietnamese tactical rationale)
     3. **Supporting game-state data** (exact observed values: e.g., `Vàng: 54g`, `Cấp: 6`, `Máu: 24 HP`, `Tộc/hệ khớp: K/DA`, `Shop khớp: Ahri`)
     4. **Conditions that change it** (clear invalidation triggers: e.g., *"Đổi sang Roll ổn định nếu máu <= 28 HP"* or *"Hoãn lên cấp nếu mất chuỗi và dưới 50 vàng"*)
     5. **Confidence / uncertainty** (`DataStatusBadge` + short `confidenceNote`, e.g., *"Dựa trên HP Live API và vàng OCR; chưa có dữ liệu sức mạnh đối thủ"*).
   - **Strict honesty rule**: If required inputs are `null` / disconnected, emit a single honest `missing`/`failed` guidance card rather than guessing. Contest/Avoid recommendations appear ONLY when the user has logged manual scouting notes (otherwise explicitly state opponent data is unavailable).

### 3.4 Comp Library & Calibrate Contexts
- **Comp Library (`COMP LIBRARY`)**:
  - Primary desktop/wide layout (responsive vertical stack at narrow widths, 2–3 column workspace when wide) containing:
    - Filterable Comp List (accent-insensitive search, Tier `ALL/S/A/B/FAV`, Style `ALL/FAST8/FAST9/REROLL`, Favorites, Pin-to-Live action, core unit portraits).
    - Selected Comp Detail (`PinnedCompCard`: 7x4 reference board, traits, carries & BiS items, early game units, priority augments, unlock hints, stage tips, Team Code copy, Summary copy, and static catalog stats with clear *"Số liệu bộ dữ liệu tĩnh"* provenance).
    - Research Sub-views inside Comp Library: `So sánh đội hình` (`CompareComps`), `Tìm hướng xoay bài` (`PivotFinder`), `Dựng bàn cờ` (`BoardBuilder`), and `Tra cứu danh mục` (`ReferenceTab` for Champions/Traits/Augments).
- **Calibrate & Diagnostics (`CALIBRATE`)**:
  - Dedicated utility tab/drawer preserving all existing tools: Spatial HUD `debug_boxes` wireframe toggle, HUD widget toggles, 16:9 `offsetX/offsetY/scaleX/scaleY` sliders + live calibration minimap, `Chụp & đọc thử` (`diagnose_ocr`) with explicit raw-vs-missing indicators, `Lưu ảnh mẫu` (`save_diagnostic_capture`), `Sync Patch` (`sync_dataset`), and shortcut reference.

### 3.5 Preserved Spatial HUD Window (`?window=hud`)
- `src/windows/SpatialHudApp.tsx` remains strictly transparent, non-interactive (`pointer-events-none`), click-through, and anchored outside OCR/CV crop zones via `src/coords.ts` (`augmentOverlayStyle`, `shopOverlayStyle`, `boardHexOverlayStyle`).
- Visual styling migrates from dark neon Hextech glow to crisp CONTROL tactical framing (high-contrast obsidian/alabaster cards with `#B82035` crimson emphasis for `NÊN CHỌN`, `MUA`, and empty carry hexes) while preserving `data-spatial-augment`, `data-spatial-shop`, `data-spatial-hex`, and `data-spatial-debug` attributes tested in `tests/ui.test.cjs`.

---

## 4. Exact Module & Ownership Blueprint (Phases 2–5)

All files MUST stay modular (`<400` lines per React module per project convention) and follow Ponytail minimalism (no unnecessary wrappers or unused abstractions).

### 4.1 Phase Ownership Matrix

| Phase | Agent | Owned Files | Key Deliverables |
| :--- | :--- | :--- | :--- |
| **Phase 1** | `auditor` | `docs/CONTROL_HCI_DESIGN.md`, `ROADMAP.md` | HCI audit, OCR/data contract, CONTROL IA, ownership blueprint, Roadmap Feature 2 tracking. |
| **Phase 2** | `foundation` | `public/fonts/*`, `index.html`, `src/styles.css`, `src/lib/dataState.ts`, `src/components/ui/AssetIcon.tsx`, `src/components/ui/ControlPrimitives.tsx` (or small split files under `src/components/ui/`) | Self-hosted Inter Variable (`font-src 'self' data:`), complete 60/30/10 CONTROL CSS tokens & utilities, 7-state `DataStatus` normalizer + honest `deriveDecisionRecommendations()`, preserved `AssetIcon` exports + accessible CONTROL primitives (`DataStatusBadge`, `MetricTile`, `TraitBadge`, `ChampionTile`, `ItemTile`, `AugmentCard`, `ShopSlotCard`, `OpponentRow`, `BoardHexCell`, `RecommendationCard`, `ControlTable`, `EmptyState`, `ErrorState`, `Tooltip`). |
| **Phase 3** | `live-ui` | `src/windows/DockApp.tsx`, `src/windows/SpatialHudApp.tsx`, `src/features/hud/LiveHudStrip.tsx`, `src/features/live/BoardWorkspace.tsx`, `src/features/live/StatisticsWorkspace.tsx`, `src/features/live/DecisionWorkspace.tsx`, `src/features/calibrate/CalibrateTab.tsx` | Context switcher (`LIVE OVERLAY` / `COMP LIBRARY` / `CALIBRATE`), compact persistent Live Command Strip with safe hit targets & error handling, `01 — BOARD`, `02 — STATISTICS` (Champions/Traits/Items/Manual Opponent Scouting), `03 — DECISION SUPPORT`, CONTROL-styled `CalibrateTab` and `SpatialHudApp`. |
| **Phase 4** | `library-ui` | `src/features/comps/CompsTab.tsx`, `src/features/comps/PinnedCompCard.tsx`, `src/features/comps/CompareComps.tsx`, `src/features/comps/ReferenceTab.tsx`, `src/features/items/ItemsTab.tsx`, `src/BoardBuilder.tsx`, `src/PivotFinder.tsx` | Full CONTROL Comp Library workspace (browser, detail, compare, pivot finder, board builder, item/catalog reference), fixing `CompsTab` hardcoded `/ 7` denominator and suggestion match formatting (`matchedTraits` + `matchedOwnedUnits` + `matchedShopUnits`), replacing blocking `window.confirm` with inline confirmation, accessible controls & focus rings. |
| **Phase 5** | `verifier` | `tests/ui.test.cjs`, `tests/compare.test.cjs`, `tests/dataState.test.cjs` (new), `LAYOUT.md`, `ROADMAP.md` (final ticks) | Update/add SSR & logic tests for CONTROL contexts, 3 Live workspaces, 7 `DataStatus` states, honest Decision Support (no fabricated metrics), `SpatialHudApp` non-occlusion, hook-order invariant; run `cargo test`, `npm test`, `npm run build`, `npx tsc --noEmit`; update `LAYOUT.md` and tick remaining `ROADMAP.md` items. |

### 4.2 Invariants & Preserved Backend Contracts
Every phase MUST preserve:
1. **Zero Rust / Tauri breaking changes**: All 17 IPC commands in `src-tauri/src/lib.rs:832-850` (`get_snapshot`, `get_catalog_summary`, `custom_team_code`, `pin_comp`, `set_source_mode`, `step_mock_scenario`, `scan_augments_now`, `set_click_through`, `hide_overlay`, `set_overlay_collapsed`, `set_debug_boxes`, `set_board_guide`, `update_calibration`, `reset_calibration`, `save_diagnostic_capture`, `diagnose_ocr`, `sync_dataset`) and event `overlay:snapshot`.
2. **2-Window routing & CSP**: `src/main.tsx` (`?window=hud` -> `SpatialHudApp`, default -> `App`/`DockApp`), `src-tauri/tauri.conf.json` CSP (`font-src 'self' data:`), hotkeys `F9` and `Ctrl+Shift+T`.
3. **OCR/CV non-occlusion geometry**: `src/coords.ts` functions (`adjustNormalizedRect`, `augmentOverlayStyle`, `shopOverlayStyle`, `boardHexOverlayStyle`) unchanged.
4. **Persistence backward compatibility**: Keep existing `localStorage` keys (`tft_overlay_favorite_comps_v1`, `tft_overlay_widgets_v1`, `tft-overlay-boards-v1-set-<N>`) and `BoardBuilder.loadBoards` validation/recovery behavior.
5. **Hook-order stability**: `DockApp` must keep all React hooks unconditional before the `if (!snapshot)` loading return (verified by `tests/ui.test.cjs:113-125`).
6. **Module reuse**: `ItemsTab` component bag props are owned by `DockApp` (or shared hook) so manual components stay synchronized between `02 — STATISTICS -> Items` and `COMP LIBRARY -> Items`.
