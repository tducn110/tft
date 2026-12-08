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

// Render DockApp (`src/App.tsx`) with seeded IPC state; no browser or extra test framework.
function render(snapshot, tab = "comps") {
  const hooks = [];
  let stateIndex = 0;
  const seeded = [snapshot, { ...data, componentItems: data.items.filter(i => i.isComponent) }, tab];
  const react = { ...React };
  for (const name of ["useState", "useEffect", "useMemo"]) {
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
    source: "mock", connected: true, liveApiConnected: false, ocrActive: false,
    windowAttached: false, windowSize: [1920, 1080], gameTimeSecs: 495,
    round: { stage: 3, round: 2 }, gold: 46, hp: 76, level: 6,
    shop: [], augments: [], ocrLatencyMs: 0,
  },
  economy: { actionLabel: "Giữ vàng", reason: "Test", tempoNote: "Test", nextInterestThreshold: 50, goldToInterest: 4 },
  rollOdds: { level: 6, odds: [30, 40, 25, 5, 0] },
  pinnedComp: null, suggestedComps: [], clickThrough: false, debugBoxes: false,
  calibration: { offsetX: 0, offsetY: 0, scaleX: 1, scaleY: 1, stage: rect, gold: rect, level: rect, shopSlots: Array(5).fill(rect), augmentSlots: Array(3).fill(rect) },
};

test("HUD preserves hook order from loading through IPC initialization and pinning", () => {
  const loading = render(null);
  assert.match(loading.html, /TFT Overlay VN/);
  for (const pinnedComp of [null, data.comps[0]]) {
    const result = render({ ...snapshot, pinnedComp });
    assert.deepEqual(result.hooks, loading.hooks, "React hook order changed after loading");
    assert.match(result.html, /VÀNG/);
    if (pinnedComp) {
      assert.ok(result.html.includes(pinnedComp.title));
      assert.match(result.html, /https:\/\/ddragon\.leagueoflegends\.com\/cdn\//);
    }
  }
});

test("comp suggestions explain active traits, owned champions, and Shop matches separately", () => {
  const comp = data.comps[0];
  const { html } = render({
    ...snapshot,
    suggestedComps: [{
      ...comp, score: 7,
      matchedUnits: ["Ahri", "Leona"],
      matchedOwnedUnits: ["Ahri"],
      matchedShopUnits: ["Leona"],
      matchedTraits: ["Biên Đạo"],
    }],
  });
  assert.match(html, /Tộc\/hệ đang kích hoạt: Biên Đạo · Đang có: Ahri · Trong Shop: Leona/);
});

test("items and calibration tabs render Hextech icon UI with the same hook order", () => {
  const { hooks } = render(snapshot);
  for (const tab of ["items", "calibrate"]) {
    const result = render(snapshot, tab);
    assert.deepEqual(result.hooks, hooks);
    assert.ok(result.html.length > 1000);
  }
  const itemsHtml = render(snapshot, "items").html;
  assert.match(itemsHtml, /Ấn Phi Thường.*Chảo Vàng \+ Nước Mắt Nữ Thần/);
  assert.match(itemsHtml, /img\/tft-item\//);
});

test("AssetIcon renders monogram fallback cleanly when offline or iconUrl is empty", () => {
  const html = renderToStaticMarkup(
    React.createElement(assetIconExports.default, { src: "", name: "Túi Đồ", cost: 4 }),
  );
  assert.match(html, />TĐ</);
  assert.doesNotMatch(html, /<img/);
});

test("pinned guide shows both unlock rules for champions with the same name", () => {
  const akali = data.champions.filter(champion => champion.name === "Akali");
  const coreUnits = akali.map(champion => ({
    apiName: champion.id, name: champion.name, cost: champion.cost, stars: 1, items: [],
  }));
  const pinnedComp = { ...data.comps[0], coreUnits };
  const { html } = render({ ...snapshot, pinnedComp });
  assert.match(html, /12 tổng cấp sao K\/DA/);
  assert.match(html, /320 True Damage Bling/);
});

test("missing Rust observations render placeholders and omit unknown odds", () => {
  const result = render({ ...snapshot,
    state: { ...snapshot.state, level: null, gold: null, hp: null },
    rollOdds: null,
    economy: { ...snapshot.economy, nextInterestThreshold: 0 },
  });
  for (const label of ["CẤP", "VÀNG", "MÁU"]) {
    assert.match(result.html, new RegExp(`${label}</div><div[^>]*>--</div>`));
  }
  assert.ok(!result.html.includes("Tỷ lệ Cấp") && !result.html.includes("Mốc 0g"));
});

test("board loads saved positions and preserves invalid storage for recovery", () => {
  const cells = Array(28).fill(null);
  cells[27] = { champion: data.champions[0].id, stars: 3, items: [data.items[0].id, "", ""] };
  const saved = { id: "board-1", title: "Bàn thử", cells };
  try {
    globalThis.localStorage = { getItem: () => JSON.stringify([saved]) };
    assert.deepEqual(boardExports.loadBoards("test"), [saved]);
    const { html } = render(snapshot, "board");
    assert.match(html, /Bàn thử/);
    assert.equal((html.match(/aria-label="Hàng \d, ô \d:/g) ?? []).length, 28);
    globalThis.localStorage = { getItem: () => JSON.stringify([{ ...saved, cells: [] }]) };
    assert.throws(() => boardExports.loadBoards("test"), /không hợp lệ/);
    assert.match(render(snapshot, "board").html, /Dữ liệu cũ được giữ lại/);
  } finally {
    delete globalThis.localStorage;
  }
});

test("saved widget preferences hide only the selected HUD panels", () => {
  try {
    globalThis.localStorage = { getItem: key => key.includes("widgets") ? '["odds", "shop"]' : null };
    const { html } = render(snapshot, "calibrate");
    assert.match(html, /Hiển thị trên HUD/);
    assert.match(html, /VÀNG/);
    assert.doesNotMatch(html, /Tỷ lệ Cấp|CỬA HÀNG \(OCR\)/);
  } finally {
    delete globalThis.localStorage;
  }
});

test("manual pivots explain all three kinds of matches without counting duplicates", () => {
  const comp = data.comps.find(entry => entry.augments.length && entry.coreUnits.some(unit => unit.items.length));
  const champion = comp.coreUnits.find(unit => unit.items.length);
  const id = champion.apiName.toLowerCase();
  const item = champion.items[0].id;
  const augment = comp.augments[0];
  const { rankPivots } = pivotExports;
  assert.deepEqual(rankPivots(data.comps, { champions: [], items: [], augments: [] }), []);
  const [result] = rankPivots([comp], { champions: [id, id], items: [item, item], augments: [augment] });
  assert.equal(result.score, 6);
  assert.deepEqual([result.champions, result.items, result.augments], [[id], [item], [augment]]);
});

test("SpatialHudCanvas anchors 3 augments, shop buy highlights, and debug boxes outside OCR crops", () => {
  const cal = {
    offsetX: 0.01,
    offsetY: -0.01,
    scaleX: 1.0,
    scaleY: 1.0,
    stage: { x: 742 / 1920, y: 8 / 1080, w: 150 / 1920, h: 32 / 1080 },
    gold: { x: 864 / 1920, y: 880 / 1080, w: 76 / 1920, h: 32 / 1080 },
    level: { x: 260 / 1920, y: 880 / 1080, w: 96 / 1920, h: 32 / 1080 },
    shopSlots: [0, 1, 2, 3, 4].map(i => ({ x: (482 + i * 201) / 1920, y: 1039 / 1080, w: 134 / 1920, h: 29 / 1080 })),
    augmentSlots: [417, 825, 1230].map(x => ({ x: x / 1920, y: 550 / 1080, w: 270 / 1920, h: 36 / 1080 })),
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
  assert.equal((html.match(/data-spatial-augment="/g) ?? []).length, 3);
  assert.equal((html.match(/data-spatial-shop="/g) ?? []).length, 1);
  assert.match(html, /NÊN CHỌN/);
  assert.match(html, /Nhận 1 Gậy Quá Khổ/);
  assert.match(html, /img\/tft-augment\/DA_BigGrabBag\.png/);
  assert.match(html, /img\/tft-champion\/DA_19_Ahri\.png/);
  assert.match(html, /data-spatial-debug="true"/);
});

test("Hybrid board awareness renders live board traits, inspected unit, and non-occluding Ghost Hex markers", () => {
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

  const dockResult = render({
    ...snapshot,
    pinnedComp: data.comps[0],
    boardGuide: true,
    state: { ...snapshot.state, board },
  });
  assert.match(dockResult.html, /BÀN CỜ: 2 tướng trên sân · 1 hàng chờ/);
  assert.match(dockResult.html, /Soi: Ahri/);
  assert.match(dockResult.html, /4 K\/DA/);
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
