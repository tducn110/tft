const assert = require("node:assert/strict");
const { existsSync, readFileSync } = require("node:fs");
const { dirname, join, resolve } = require("node:path");
const { test } = require("node:test");
const ts = require("typescript");
const React = require("react");
const { renderToStaticMarkup } = require("react-dom/server");
const data = require("../crates/tft-core/data/tft_vi_set19.json");

const icons = new Proxy({}, { get: () => () => null });

function resolveTsFile(baseDir, spec) {
  const base = resolve(baseDir, spec);
  for (const ext of ["", ".tsx", ".ts"]) {
    if (existsSync(base + ext)) return base + ext;
  }
  throw new Error(`Cannot resolve TS module ${spec} from ${baseDir}`);
}

function createTsLoader(overrides = {}) {
  const cache = new Map();
  function loadFile(absPath) {
    if (cache.has(absPath)) return cache.get(absPath).exports;
    const mod = { exports: {} };
    cache.set(absPath, mod);
    const code = ts.transpileModule(readFileSync(absPath, "utf8"), {
      fileName: absPath,
      compilerOptions: {
        target: ts.ScriptTarget.ES2022,
        module: ts.ModuleKind.CommonJS,
        jsx: ts.JsxEmit.ReactJSX,
      },
    }).outputText;
    const localRequire = (spec) => {
      if (Object.prototype.hasOwnProperty.call(overrides, spec)) {
        return overrides[spec];
      }
      if (spec.startsWith("./") || spec.startsWith("../")) {
        return loadFile(resolveTsFile(dirname(absPath), spec));
      }
      return require(spec);
    };
    new Function("require", "module", "exports", code)(localRequire, mod, mod.exports);
    return mod.exports;
  }
  return loadFile;
}

const defaultLoad = createTsLoader({ "lucide-react": icons });
const boardExports = defaultLoad(join(__dirname, "../src/BoardBuilder.tsx"));
const pivotExports = defaultLoad(join(__dirname, "../src/PivotFinder.tsx"));
const coordsExports = defaultLoad(join(__dirname, "../src/coords.ts"));
const spatialHudExports = defaultLoad(join(__dirname, "../src/windows/SpatialHudApp.tsx"));
const assetIconExports = defaultLoad(join(__dirname, "../src/components/ui/AssetIcon.tsx"));

// Render DockApp (`src/windows/DockApp.tsx`) with seeded React state; no browser or extra framework.
function render(
  snapshot,
  {
    context = "live",
    liveTab = "board",
    statsSubTab = "champions",
    libraryTab = "comps",
    collapsed = false,
    riotPanelOpen = false,
  } = {},
) {
  const hooks = [];
  let stateIndex = 0;
  const seeded = [
    snapshot,
    { ...data, componentItems: data.items.filter((i) => i.isComponent) },
    context,
    liveTab,
    statsSubTab,
    libraryTab,
    collapsed,
    riotPanelOpen,
  ];
  const react = { ...React };
  for (const name of ["useState", "useEffect", "useMemo", "useCallback"]) {
    react[name] = (...args) => {
      hooks.push(name);
      if (name === "useState") {
        const index = stateIndex++;
        if (index < seeded.length) args[0] = seeded[index];
      }
      return React[name](...args);
    };
  }
  const dockPath = join(__dirname, "../src/windows/DockApp.tsx");
  const loadWithTrackedReact = createTsLoader({ "lucide-react": icons });
  const dockCode = ts.transpileModule(readFileSync(dockPath, "utf8"), {
    fileName: dockPath,
    compilerOptions: {
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.CommonJS,
      jsx: ts.JsxEmit.ReactJSX,
    },
  }).outputText;
  const mod = { exports: {} };
  new Function("require", "module", "exports", dockCode)(
    (spec) => {
      if (spec === "react") return react;
      if (spec === "lucide-react") return icons;
      if (spec.startsWith("./") || spec.startsWith("../")) {
        return loadWithTrackedReact(resolveTsFile(dirname(dockPath), spec));
      }
      return require(spec);
    },
    mod,
    mod.exports,
  );
  const html = renderToStaticMarkup(React.createElement(mod.exports.default));
  return { hooks, html };
}

const rect = { x: 0, y: 0, w: 0.1, h: 0.1 };
const snapshot = {
  state: {
    source: "live", connected: true, liveApiConnected: true, ocrActive: true,
    windowAttached: true, windowSize: [1920, 1080], gameTimeSecs: 495,
    round: { stage: 3, round: 2 }, gold: 46, hp: 76, level: 6,
    shop: [], augments: [], ocrLatencyMs: 65,
    player: {
      riotId: "tducn#2111", gameName: "tducn", tagLine: "2111", region: "vn2",
      source: "pinned_default", puuid: null, tier: null, rank: null, leaguePoints: null,
      wins: null, losses: null, inActiveGame: null, activeGameId: null,
      apiKeyConfigured: false, statusMessage: null,
    },
    lobbyPlayers: [],
  },
  economy: {
    action: "save",
    actionLabel: "Giữ vàng",
    reason: "Tích thêm 4 vàng lên mốc 50",
    tempoNote: "Nhịp 3-2",
    nextInterestThreshold: 50,
    goldToInterest: 4,
  },
  rollOdds: { level: 6, odds: [30, 40, 25, 5, 0] },
  pinnedComp: null,
  suggestedComps: [],
  clickThrough: false,
  debugBoxes: false,
  calibration: {
    offsetX: 0, offsetY: 0, scaleX: 1, scaleY: 1,
    stage: rect, gold: rect, level: rect,
    shopSlots: Array(5).fill(rect),
    augmentSlots: Array(3).fill(rect),
  },
};

test("DockApp has ONLY LIVE OVERLAY and COMP LIBRARY contexts (no CALIBRATE or Demo UI) and preserves hook order", () => {
  assert.equal(existsSync(join(__dirname, "../src/features/calibrate/CalibrateTab.tsx")), false, "CalibrateTab.tsx must be deleted");

  const loading = render(null);
  assert.match(loading.html, /TFT Overlay VN/);

  for (const pinnedComp of [null, data.comps[0]]) {
    const live = render({ ...snapshot, pinnedComp }, { context: "live", liveTab: "board" });
    assert.deepEqual(live.hooks, loading.hooks, "React hook order changed after loading");
    assert.match(live.html, /LIVE OVERLAY/);
    assert.match(live.html, /COMP LIBRARY/);
    assert.doesNotMatch(live.html, />CALIBRATE</, "CALIBRATE tab must be removed");
    assert.doesNotMatch(live.html, /Đổi vòng Demo|DEMO\s+\d/, "Demo UI controls must be removed");
    assert.match(live.html, /01.*BOARD/);
    assert.match(live.html, /02.*STATISTICS/);
    assert.match(live.html, /03.*DECISION SUPPORT/);
    assert.match(live.html, /tducn#2111/);
    assert.match(live.html, /VÀNG/);
    if (pinnedComp) {
      assert.ok(live.html.includes(pinnedComp.title));
      assert.match(live.html, /https:\/\/ddragon\.leagueoflegends\.com\/cdn\//);
    }
  }

  for (const cfg of [
    { context: "live", liveTab: "stats", statsSubTab: "champions" },
    { context: "live", liveTab: "stats", statsSubTab: "traits" },
    { context: "live", liveTab: "stats", statsSubTab: "items" },
    { context: "live", liveTab: "stats", statsSubTab: "opponents" },
    { context: "live", liveTab: "decision" },
    { context: "live", liveTab: "board", riotPanelOpen: true },
    { context: "library", libraryTab: "comps" },
    { context: "library", libraryTab: "compare" },
    { context: "library", libraryTab: "pivot" },
    { context: "library", libraryTab: "board" },
    { context: "library", libraryTab: "items" },
    { context: "library", libraryTab: "reference" },
  ]) {
    const result = render(snapshot, cfg);
    assert.deepEqual(result.hooks, loading.hooks, `Hook order drifted on ${JSON.stringify(cfg)}`);
    assert.ok(result.html.length > 800);
  }
});

test("LiveHudStrip isolates data-tauri-drag-region and renders tducn#2111 Riot API config panel", () => {
  const { html } = render(snapshot, { context: "live", riotPanelOpen: true });
  const dragMatches = [...html.matchAll(/<div[^>]*data-tauri-drag-region="true"[^>]*>([\s\S]*?)<\/div>/g)];
  assert.equal(dragMatches.length, 1, "Expected exactly one drag region container");
  assert.doesNotMatch(dragMatches[0][1], /<button\b/, "data-tauri-drag-region must not wrap interactive buttons");
  assert.match(html, /role="toolbar" aria-label="Điều khiển cửa sổ"/);
  assert.match(html, /aria-label="Cấu hình Riot ID và Riot API"/);
  assert.match(html, /id="riot-player-id"/);
  assert.match(html, /value="tducn#2111"/);
  assert.match(html, /id="riot-player-region"/);
  assert.match(html, /id="riot-api-key"/);
  assert.match(html, /Lưu &amp; Đồng bộ/);
  assert.match(html, /Đồng bộ lại/);
});

test("LIVE OVERLAY workspaces render live lobbyPlayers in 02 Statistics and 5-part 03 Decision Support", () => {
  const lobbySnap = {
    ...snapshot,
    state: {
      ...snapshot.state,
      lobbyPlayers: [
        { riotId: "tducn#2111", isSelf: true, isDead: false, level: 6, source: "live_api" },
        { riotId: "PlayerTwo#VN2", isSelf: false, isDead: false, level: 7, source: "live_api" },
        { riotId: "PlayerThree#VN2", isSelf: false, isDead: true, level: 5, source: "riot_spectator" },
      ],
    },
  };
  const statsOpp = render(lobbySnap, { context: "live", liveTab: "stats", statsSubTab: "opponents" }).html;
  assert.match(statsOpp, /02 — Thống kê trận đấu/);
  assert.match(statsOpp, /Sảnh trực tiếp \(3\)/);
  assert.match(statsOpp, />BẠN</);
  assert.match(statsOpp, /tducn#2111/);
  assert.match(statsOpp, /PlayerTwo#VN2/);
  assert.match(statsOpp, /Đang sống · Live API/);
  assert.match(statsOpp, /Bị loại · Riot API/);

  const statsItems = render(snapshot, { context: "live", liveTab: "stats", statsSubTab: "items" }).html;
  assert.match(statsItems, /Nhập thủ công/);

  const decision = render(snapshot, { context: "live", liveTab: "decision" }).html;
  assert.match(decision, /03 — Hỗ trợ quyết định/);
  assert.match(decision, /data-recommendation-id="economy-save"/);
  assert.match(decision, /Dữ liệu hỗ trợ/);
  assert.match(decision, /Điều kiện thay đổi quyết định/);
  assert.match(decision, /Chưa có dữ liệu tranh bài từ 7 đối thủ/);
});

test("COMP LIBRARY separates selection from pinning, hosts Cập nhật Patch, uses dynamic unit count, and does not invent stats", () => {
  const { html } = render({ ...snapshot, pinnedComp: null }, { context: "library", libraryTab: "comps" });
  assert.match(html, /aria-label="Điều hướng chính"/);
  assert.match(html, /aria-label="Danh sách đội hình"/);
  assert.match(html, /aria-label="Chi tiết đội hình"/);
  assert.match(html, /aria-label="Thông tin đội hình"/);
  assert.match(html, /Cập nhật Patch/);
  assert.match(html, /Ghim bài/);
  assert.match(html, /Dataset hiện chưa có số liệu trận cho bài này/);
  assert.match(html, new RegExp(data.comps[0].title.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  assert.match(html, new RegExp(`${data.comps[0].coreUnits.length} tướng`));
  assert.doesNotMatch(html, /\/\s*7<\/div>/, "CompsTab must not hardcode / 7 unit count");
});

test("comp suggestions explain active traits, owned champions, and Shop matches separately", () => {
  const comp = data.comps[0];
  const { html } = render(
    {
      ...snapshot,
      suggestedComps: [{
        ...comp, score: 7,
        matchedUnits: ["Ahri", "Leona"],
        matchedOwnedUnits: ["Ahri"],
        matchedShopUnits: ["Leona"],
        matchedTraits: ["Biên Đạo"],
      }],
    },
    { context: "library", libraryTab: "comps" },
  );
  assert.match(html, /Tộc\/hệ đang kích hoạt: Biên Đạo · Đang có: Ahri · Trong Shop: Leona/);
});

test("items tab renders CONTROL UI with real item icons and manual provenance", () => {
  const itemsHtml = render(snapshot, { context: "library", libraryTab: "items" }).html;
  assert.match(itemsHtml, /Nhập thủ công — không đọc qua OCR/);
  assert.match(itemsHtml, /Ấn Phi Thường.*Chảo Vàng \+ Nước Mắt Nữ Thần/);
  assert.match(itemsHtml, /img\/tft-item\//);
});

test("defaultInspectPanelRect covers 8 right-side players without overlapping board hexes, and renders in SpatialHudCanvas debugBoxes", () => {
  const { defaultInspectPanelRect, defaultBoardHexRect } = coordsExports;
  const panel = defaultInspectPanelRect();
  assert.ok(panel.x >= 0 && panel.x + panel.w <= 1, "inspectPanel must stay within horizontal bounds");
  assert.ok(panel.y >= 0 && panel.y + panel.h <= 1, "inspectPanel must stay within vertical bounds");
  assert.ok(panel.h > 0.5, "inspectPanel must span a tall vertical 8-player column");
  for (let i = 0; i < 28; i++) {
    const hex = defaultBoardHexRect(i);
    assert.ok(hex.x + hex.w <= panel.x, `board hex ${i} must not overlap inspectPanel`);
  }

  const html = renderToStaticMarkup(
    React.createElement(spatialHudExports.SpatialHudCanvas, {
      snapshot: { ...snapshot, debugBoxes: true },
    }),
  );
  assert.match(html, /data-spatial-inspect="8-players"/);
  assert.match(html, /SOI 8 NHÀ/);
  for (let i = 1; i <= 8; i++) {
    assert.match(html, new RegExp(`>P${i}</span>`), `Spatial HUD debug box missing row P${i}`);
  }
});

test("AssetIcon renders hook-free monogram fallback cleanly when offline or iconUrl is empty", () => {
  const html = renderToStaticMarkup(
    React.createElement(assetIconExports.default, { src: "", name: "Túi Đồ", cost: 4 }),
  );
  assert.match(html, />TĐ</);
  assert.doesNotMatch(html, /<img/);
});

test("pinned guide shows both unlock rules for champions with the same name", () => {
  const akali = data.champions.filter((champion) => champion.name === "Akali");
  const coreUnits = akali.map((champion) => ({
    apiName: champion.id, name: champion.name, cost: champion.cost, stars: 1, items: [], boardIndex: null,
  }));
  const pinnedComp = { ...data.comps[0], coreUnits };
  const { html } = render({ ...snapshot, pinnedComp }, { context: "library", libraryTab: "comps" });
  assert.match(html, /12 tổng cấp sao K\/DA/);
  assert.match(html, /320 True Damage Bling/);
});

test("missing Rust observations render '--' placeholders and omit unknown odds", () => {
  const result = render(
    {
      ...snapshot,
      state: { ...snapshot.state, source: "live", connected: false, liveApiConnected: false, ocrActive: false, round: { stage: 0, round: 0 }, level: null, gold: null, hp: null },
      rollOdds: null,
      economy: { ...snapshot.economy, nextInterestThreshold: 0 },
    },
    { context: "live", liveTab: "board" },
  );
  for (const label of ["VÒNG", "CẤP", "VÀNG", "MÁU"]) {
    assert.match(result.html, new RegExp(`${label}</span>[\\s\\S]{0,400}>--</div>`));
  }
  assert.match(result.html, /BÀN CỜ: --<\/span>/);
  assert.ok(!result.html.includes("Tỷ lệ Cấp") && !result.html.includes("Mốc 0g"));
});

test("BoardBuilder uses inline confirmation (no window.confirm), loads saved boards, and preserves invalid storage", () => {
  const boardSource = readFileSync(join(__dirname, "../src/BoardBuilder.tsx"), "utf8");
  assert.doesNotMatch(boardSource, /window\.confirm|\bconfirm\(/, "BoardBuilder must use inline confirmation, never window.confirm");

  const cells = Array(28).fill(null);
  cells[27] = { champion: data.champions[0].id, stars: 3, items: [data.items[0].id, "", ""] };
  const saved = { id: "board-1", title: "Bàn thử", cells };
  try {
    globalThis.localStorage = { getItem: () => JSON.stringify([saved]) };
    assert.deepEqual(boardExports.loadBoards("test"), [saved]);
    const { html } = render(snapshot, { context: "library", libraryTab: "board" });
    assert.match(html, /Bàn thử/);
    assert.equal((html.match(/aria-label="Hàng \d, ô \d:/g) ?? []).length, 28);
    globalThis.localStorage = { getItem: () => JSON.stringify([{ ...saved, cells: [] }]) };
    assert.throws(() => boardExports.loadBoards("test"), /không hợp lệ/);
    assert.match(render(snapshot, { context: "library", libraryTab: "board" }).html, /Dữ liệu cũ được giữ lại/);
  } finally {
    delete globalThis.localStorage;
  }
});

test("manual pivots explain all three kinds of matches without counting duplicates", () => {
  const comp = data.comps.find((entry) => entry.augments.length && entry.coreUnits.some((unit) => unit.items.length));
  const champion = comp.coreUnits.find((unit) => unit.items.length);
  const id = champion.apiName.toLowerCase();
  const item = champion.items[0].id;
  const augment = comp.augments[0];
  const { rankPivots } = pivotExports;
  assert.deepEqual(rankPivots(data.comps, { champions: [], items: [], augments: [] }), []);
  const [result] = rankPivots([comp], { champions: [id, id], items: [item, item], augments: [augment] });
  assert.equal(result.score, 6);
  assert.deepEqual([result.champions, result.items, result.augments], [[id], [item], [augment]]);
});

test("SpatialHudCanvas preserves transparent root, non-occluding anchors, and data-spatial-* attributes", () => {
  const cal = {
    offsetX: 0.01,
    offsetY: -0.01,
    scaleX: 1.0,
    scaleY: 1.0,
    stage: { x: 742 / 1920, y: 8 / 1080, w: 150 / 1920, h: 32 / 1080 },
    gold: { x: 864 / 1920, y: 880 / 1080, w: 76 / 1920, h: 32 / 1080 },
    level: { x: 260 / 1920, y: 880 / 1080, w: 96 / 1920, h: 32 / 1080 },
    shopSlots: [0, 1, 2, 3, 4].map((i) => ({ x: (482 + i * 201) / 1920, y: 1039 / 1080, w: 134 / 1920, h: 29 / 1080 })),
    augmentSlots: [417, 825, 1230].map((x) => ({ x: x / 1920, y: 550 / 1080, w: 270 / 1920, h: 36 / 1080 })),
  };
  const { adjustNormalizedRect, augmentOverlayStyle, shopOverlayStyle } = coordsExports;
  const augCrop = adjustNormalizedRect(cal.augmentSlots[1], cal);
  const augPos = augmentOverlayStyle(cal.augmentSlots[1], cal);
  assert.ok(parseFloat(augPos.top) > (augCrop.y + augCrop.h) * 100, "augment card must sit below OCR crop");

  const shopCrop = adjustNormalizedRect(cal.shopSlots[0], cal);
  const shopPos = shopOverlayStyle(cal.shopSlots[0], cal);
  assert.ok(parseFloat(shopPos.top) < shopCrop.y * 100, "shop badge must sit above nameplate OCR crop");

  const spatialSnap = {
    ...snapshot,
    pinnedComp: data.comps[0],
    debugBoxes: true,
    calibration: cal,
    state: {
      ...snapshot.state,
      shop: [
        { slot: 0, rawText: "Ahri", matchedChampion: "Ahri", matchedApiName: "DA_19_Ahri", iconUrl: "https://ddragon.leagueoflegends.com/cdn/16.23.1/img/tft-champion/DA_19_Ahri.png", cost: 4, shouldBuy: true, highlightReason: "Tướng chủ lực đội hình" },
        { slot: 1, rawText: "Gnar", matchedChampion: "Gnar", matchedApiName: "DA_Gnar19", iconUrl: "", cost: 1, shouldBuy: false, highlightReason: null },
      ],
      augments: [
        { slot: 0, rawText: "Túi Đồ Cỡ Đại", matchedAugment: "Túi Đồ Cỡ Đại", iconUrl: "https://ddragon.leagueoflegends.com/cdn/16.23.1/img/tft-augment/DA_BigGrabBag.png", tier: "S", rarity: "Vàng", description: "Nhận 3 trang bị thành phần ngẫu nhiên.", recommended: false, reason: "Hạng S (TFTAcademy)" },
        { slot: 1, rawText: "Thợ Rèn Gậy II", matchedAugment: "Thợ Rèn Gậy II", iconUrl: "", tier: "A", rarity: "Vàng", description: "Nhận 1 Gậy Quá Khổ và gói trang bị phép.", recommended: true, reason: "Hợp bài đang ghim • Hạng A" },
        { slot: 2, rawText: "Xứng Đáng Chờ Đợi", matchedAugment: "Xứng Đáng Chờ Đợi", iconUrl: "", tier: "B", rarity: "Bạc", description: "Nhận 1 tướng 1 vàng mỗi vòng.", recommended: false, reason: "Hạng B (TFTAcademy)" },
      ],
    },
  };
  const html = renderToStaticMarkup(React.createElement(spatialHudExports.SpatialHudCanvas, { snapshot: spatialSnap }));
  assert.match(html, /class="spatial-hud-root pointer-events-none/);
  assert.match(html, /data-spatial-pill="true"/);
  assert.match(html, /Vòng 3-2/);
  assert.match(html, /F8 Lõi/);
  assert.equal((html.match(/data-spatial-augment="/g) ?? []).length, 3);
  assert.equal((html.match(/data-spatial-shop="/g) ?? []).length, 1);
  assert.match(html, /NÊN CHỌN/);
  assert.match(html, /Nhận 1 Gậy Quá Khổ/);
  assert.match(html, /img\/tft-augment\/DA_BigGrabBag\.png/);
  assert.match(html, /img\/tft-champion\/DA_19_Ahri\.png/);
  assert.match(html, /data-spatial-debug="true"/);
});

test("Hybrid board awareness renders 01 Board workspace traits, inspected unit, and non-occluding Ghost Hex markers", () => {
  const cal = {
    offsetX: 0, offsetY: 0, scaleX: 1, scaleY: 1,
    stage: rect, gold: rect, level: rect,
    shopSlots: Array(5).fill(rect),
    augmentSlots: Array(3).fill(rect),
  };
  const { adjustNormalizedRect, boardHexOverlayStyle, defaultBoardHexRect } = coordsExports;
  const hexScan = adjustNormalizedRect(defaultBoardHexRect(27), cal);
  const hexOverlay = boardHexOverlayStyle(27, cal);
  assert.ok(parseFloat(hexOverlay.top) > (hexScan.y + hexScan.h) * 100, "Ghost Hex marker must sit below HP/star scan zone");

  const board = {
    occupiedHexes: [{ index: 4, stars: 2 }, { index: 27, stars: 3 }],
    benchSlots: [{ index: 0, stars: 1 }],
    observedTraits: [{ id: "DA_KDA19", name: "K/DA", iconUrl: "", count: 4 }],
    inspectedUnit: { apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4 },
    knownUnits: [{ apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4 }],
    positioning: {
      matchedCount: 2,
      targetCount: 3,
      misplacedIndices: [],
      summary: "Khớp 2/3 ô · Còn trống ô chủ lực Alune (H4-Ô5)",
      markers: [
        { boardIndex: 4, apiName: "DA_Garen19", name: "Garen", iconUrl: "", cost: 4, isCarry: true, occupied: true },
        { boardIndex: 25, apiName: "DA_Alune19", name: "Alune", iconUrl: "", cost: 4, isCarry: true, occupied: false },
        { boardIndex: 27, apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4, isCarry: true, occupied: true },
      ],
    },
  };

  const dockResult = render(
    {
      ...snapshot,
      pinnedComp: data.comps[0],
      boardGuide: true,
      state: { ...snapshot.state, board },
    },
    { context: "live", liveTab: "board" },
  );
  assert.match(dockResult.html, /BÀN CỜ: 2 tướng trên sân · 1 hàng chờ/);
  assert.match(dockResult.html, /Soi: Ahri/);
  assert.match(dockResult.html, /K\/DA/);
  assert.match(dockResult.html, /Còn trống ô chủ lực Alune/);

  const ghostHtml = renderToStaticMarkup(
    React.createElement(spatialHudExports.SpatialHudCanvas, {
      snapshot: { ...snapshot, pinnedComp: data.comps[0], boardGuide: true, calibration: cal, state: { ...snapshot.state, board } },
    }),
  );
  assert.equal((ghostHtml.match(/data-spatial-hex="/g) ?? []).length, 3);
  assert.match(ghostHtml, /Alune/);

  // When 3-card Augment modal opens, Ghost Hexes auto-hide to prevent visual collision.
  const modalHtml = renderToStaticMarkup(
    React.createElement(spatialHudExports.SpatialHudCanvas, {
      snapshot: {
        ...snapshot,
        pinnedComp: data.comps[0],
        boardGuide: true,
        calibration: cal,
        state: {
          ...snapshot.state,
          board,
          augments: [{ slot: 0, rawText: "Túi Đồ Cỡ Đại", matchedAugment: "Túi Đồ Cỡ Đại", tier: "S", rarity: "Vàng", description: "Test", recommended: true, reason: "Hạng S" }],
        },
      },
    }),
  );
  assert.equal((modalHtml.match(/data-spatial-hex="/g) ?? []).length, 0);
  assert.equal((modalHtml.match(/data-spatial-augment="/g) ?? []).length, 1);
});

test("reference catalog searches Vietnamese names without accents and uses only patch data", () => {
  const { referenceRows } = defaultLoad(join(__dirname, "../src/features/comps/ReferenceTab.tsx"));
  const championRows = referenceRows(data, "champions", "ahri");
  assert.ok(championRows.some((row) => row.name === "Ahri"));
  const traitRows = referenceRows(data, "traits", "bien dao");
  assert.ok(traitRows.some((row) => row.name === "Biên Đạo" && row.meta.includes("Mốc")));
  const augmentRows = referenceRows(data, "augments", "tui do co dai");
  assert.ok(augmentRows.some((row) => row.name === "Túi Đồ Cỡ Đại"));
  assert.deepEqual(referenceRows(data, "champions", "not-a-champion"), []);

  const refHtml = render(snapshot, { context: "library", libraryTab: "reference" }).html;
  assert.doesNotMatch(refHtml, /role="tab"[^>]*aria-pressed=/, "role=tab buttons must not set aria-pressed");
});

test("SpatialHudCanvas pill marks stale gold/hp instead of showing them as live values", () => {
  const obs = (value, status) => ({ value, status, source: "ocr", confidence: null, observedAtMs: 1, frameId: 1 });
  const staleSnap = {
    ...snapshot,
    state: {
      ...snapshot.state,
      connected: true,
      gold: 46,
      hp: 76,
      level: 6,
      observations: { round: obs({ stage: 3, round: 2 }, "observed"), gold: obs(46, "stale"), hp: obs(76, "observed"), level: obs(6, "observed"), xp: obs(null, "unknown") },
    },
  };
  const html = renderToStaticMarkup(React.createElement(spatialHudExports.SpatialHudCanvas, { snapshot: staleSnap }));
  assert.match(html, /46g \(cũ\)/);
  assert.doesNotMatch(html, /76 HP \(cũ\)/);
  assert.doesNotMatch(html, /Cấp 6 \(cũ\)/);
});

test("LiveHudStrip exposes HUD wireframe toggle + Riot Proxy mode, and SpatialHudCanvas renders 10 item bench boxes", () => {
  const proxySnap = {
    ...snapshot,
    debugBoxes: true,
    state: {
      ...snapshot.state,
      player: { ...snapshot.state.player, apiKeyConfigured: true, apiAccessMode: "proxy" },
      board: {
        occupiedHexes: [],
        benchSlots: [],
        observedTraits: [],
        inspectedUnit: null,
        knownUnits: [],
        itemBenchCount: 2,
        observedItems: [{ id: "TFT_Item_BFSword", name: "Kiếm B.F.", iconUrl: "", isComponent: true }],
        positioning: null,
      },
    },
  };
  const hudStripHtml = render(proxySnap, { context: "live", riotPanelOpen: true }).html;
  assert.match(hudStripHtml, /aria-label="Kiểm tra khung HUD và vùng OCR"/);
  assert.match(hudStripHtml, /Riot Proxy sẵn sàng/);

  const personalKeySnap = {
    ...proxySnap,
    state: {
      ...proxySnap.state,
      player: { ...proxySnap.state.player, apiKeyConfigured: true, apiAccessMode: "personal_key" },
    },
  };
  const keyHtml = render(personalKeySnap, { context: "live", riotPanelOpen: true }).html;
  assert.match(keyHtml, /API Key cá nhân/);
  assert.match(keyHtml, /Dùng Riot Proxy/);

  const itemsHtml = render(proxySnap, { context: "live", liveTab: "stats", statsSubTab: "items" }).html;
  assert.match(itemsHtml, /Overlay CV: 2\/10 ô khay đồ/);
  assert.match(itemsHtml, /Kiếm B\.F\./);

  const debugHtml = renderToStaticMarkup(
    React.createElement(spatialHudExports.SpatialHudCanvas, { snapshot: proxySnap }),
  );
  assert.match(debugHtml, /ĐỒ 1/);
  assert.match(debugHtml, /ĐỒ 10/);

  // SpatialHudCanvas renders all 4 Ghost Hex matchStatus states (exact, wrong_unit, occupied_unverified, empty)
  const hexStateHtml = renderToStaticMarkup(
    React.createElement(spatialHudExports.SpatialHudCanvas, {
      snapshot: {
        ...snapshot,
        pinnedComp: data.comps[0],
        boardGuide: true,
        state: {
          ...snapshot.state,
          board: {
            occupiedHexes: [],
            benchSlots: [],
            observedTraits: [],
            inspectedUnit: null,
            knownUnits: [],
            positioning: {
              matchedCount: 2,
              targetCount: 4,
              misplacedIndices: [],
              summary: "Sai tướng tại H1-Ô2",
              markers: [
                { boardIndex: 0, apiName: "DA_19_Ahri", name: "Ahri", cost: 4, isCarry: true, occupied: true, matchStatus: "exact", detectedUnitName: "Ahri" },
                { boardIndex: 1, apiName: "DA_Alune19", name: "Alune", cost: 4, isCarry: true, occupied: true, matchStatus: "wrong_unit", detectedUnitName: "Gnar" },
                { boardIndex: 2, apiName: "DA_Garen19", name: "Garen", cost: 4, isCarry: false, occupied: true, matchStatus: "occupied_unverified", detectedUnitName: null },
                { boardIndex: 3, apiName: "DA_Leona19", name: "Leona", cost: 2, isCarry: false, occupied: false, matchStatus: "empty", detectedUnitName: null },
              ],
            },
          },
        },
      },
    }),
  );
  assert.match(hexStateHtml, /data-hex-status="exact"/);
  assert.match(hexStateHtml, /data-hex-status="wrong_unit"/);
  assert.match(hexStateHtml, /Sai: Gnar/);
  assert.match(hexStateHtml, /data-hex-status="occupied_unverified"/);
  assert.match(hexStateHtml, /data-hex-status="empty"/);

  // Diacritic-insensitive filterMetaComps and PivotFinder augment/item matching
  const { filterMetaComps, buildChampionByApi } = defaultLoad(join(__dirname, "../src/features/comps/catalogSelectors.ts"));
  const unaccentedHits = filterMetaComps(data, "phap su", "ALL", "ALL", new Set(), buildChampionByApi(data));
  assert.ok(unaccentedHits.length > 0);
  const { rankPivots } = pivotExports;
  const augTarget = data.comps.find((c) => c.augments.some((a) => /[àáạảãâăđêôơư]/i.test(a)));
  const strippedAug = augTarget.augments.find((a) => /[àáạảãâăđêôơư]/i.test(a))
    .normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/g, "d").replace(/Đ/g, "D").toLowerCase();
  const pivotHits = rankPivots([augTarget], { champions: [], items: [], augments: [strippedAug] });
  assert.equal(pivotHits.length, 1);

  // Linear height-anchored projection matches stretch on 16:9 and shifts centered/left/right panels on 16:10 & 4:3
  const { projectAnchoredRect, shopOverlayStyle, augmentOverlayStyle, boardHexOverlayStyle } = coordsExports;
  const cal169 = {
    offsetX: 0, offsetY: 0, scaleX: 1, scaleY: 1,
    stage: { x: 742 / 1920, y: 8 / 1080, w: 150 / 1920, h: 32 / 1080 },
    gold: { x: 864 / 1920, y: 880 / 1080, w: 76 / 1920, h: 32 / 1080 },
    level: { x: 260 / 1920, y: 880 / 1080, w: 96 / 1920, h: 32 / 1080 },
    shopSlots: [{ x: 482 / 1920, y: 1039 / 1080, w: 134 / 1920, h: 29 / 1080 }],
    augmentSlots: [{ x: 417 / 1920, y: 524 / 1080, w: 270 / 1920, h: 56 / 1080 }],
    traitPanel: { x: 6 / 1920, y: 185 / 1080, w: 210 / 1920, h: 495 / 1080 },
    inspectPanel: { x: 1680 / 1920, y: 188 / 1080, w: 224 / 1920, h: 596 / 1080 },
  };
  const same1080 = projectAnchoredRect(cal169.shopSlots[0], cal169, [1920, 1080], "center");
  assert.ok(Math.abs(same1080.x - cal169.shopSlots[0].x) < 1e-6);
  const shop1610 = projectAnchoredRect(cal169.shopSlots[0], cal169, [1440, 900], "center");
  assert.ok(Math.abs(shop1610.x * 1440 - 321.667) < 1 && Math.abs(shop1610.w * 1440 - 111.667) < 1);
  const lvl43 = projectAnchoredRect(cal169.level, cal169, [1024, 768], "center");
  assert.ok(Math.abs(lvl43.x * 1024 - 14.222) < 1 && Math.abs(lvl43.w * 1024 - 68.267) < 1);
  const trait1610 = projectAnchoredRect(cal169.traitPanel, cal169, [1440, 900], "left");
  assert.ok(Math.abs(trait1610.x * 1440 - 5) < 0.5);
  const inspect1610 = projectAnchoredRect(cal169.inspectPanel, cal169, [1440, 900], "right");
  assert.ok(Math.abs(inspect1610.x * 1440 - 1240) < 0.5);
  const shopStyle1610 = shopOverlayStyle(cal169.shopSlots[0], cal169, [1440, 900]);
  const augStyle1610 = augmentOverlayStyle(cal169.augmentSlots[0], cal169, [1440, 900]);
  const hexStyle1610 = boardHexOverlayStyle(27, cal169, [1440, 900]);
  assert.ok(parseFloat(shopStyle1610.left) < parseFloat(shopOverlayStyle(cal169.shopSlots[0], cal169, [1920, 1080]).left));
  assert.ok(parseFloat(augStyle1610.left) < parseFloat(augmentOverlayStyle(cal169.augmentSlots[0], cal169, [1920, 1080]).left));
  assert.ok(parseFloat(hexStyle1610.left) > 50);

  // SpatialHudCanvas consumes backend resolvedLayout as single source of truth when present
  const resolvedHtml = renderToStaticMarkup(
    React.createElement(spatialHudExports.SpatialHudCanvas, {
      snapshot: {
        ...snapshot,
        debugBoxes: true,
        resolvedLayout: {
          windowSize: [1920, 1080],
          status: "anchor_verified",
          stage: { x: 0.4, y: 0.01, w: 0.08, h: 0.03 },
          gold: { x: 0.45, y: 0.81, w: 0.04, h: 0.03 },
          level: { x: 0.13, y: 0.81, w: 0.05, h: 0.03 },
          traitPanel: { x: 0.01, y: 0.2, w: 0.1, h: 0.4 },
          inspectPanel: { x: 0.875, y: 0.174, w: 0.116, h: 0.551 },
          unitInspectPanel: { x: 0.76, y: 0.194, w: 0.108, h: 0.388 },
          shopSlots: Array(5).fill({ x: 0.25, y: 0.96, w: 0.07, h: 0.027 }),
          augmentSlots: Array(3).fill({ x: 0.217, y: 0.485, w: 0.14, h: 0.052 }),
          boardHexes: Array(28).fill({ x: 0.3, y: 0.35, w: 0.045, h: 0.053 }),
          benchSlots: Array(9).fill({ x: 0.2, y: 0.62, w: 0.05, h: 0.057 }),
          itemBenchSlots: Array(10).fill({ x: 0.15, y: 0.5, w: 0.02, h: 0.02 }),
        },
      },
    }),
  );
  assert.match(resolvedHtml, /SOI TƯỚNG/);
  assert.match(resolvedHtml, /SOI 8 NHÀ/);
});
