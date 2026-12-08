const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const ts = require("typescript");
const React = require("react");
const { renderToStaticMarkup } = require("react-dom/server");
const data = require("../crates/tft-core/data/tft_vi_set19.json");

const compiled = ts.transpileModule(
  readFileSync(join(__dirname, "../src/App.tsx"), "utf8"),
  { compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX } },
).outputText;

const boardModule = { exports: {} };
const boardCode = ts.transpileModule(readFileSync(join(__dirname, "../src/BoardBuilder.tsx"), "utf8"), {
  compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX },
}).outputText;
new Function("require", "module", "exports", boardCode)(require, boardModule, boardModule.exports);
const pivotModule = { exports: {} };
const pivotCode = ts.transpileModule(readFileSync(join(__dirname, "../src/PivotFinder.tsx"), "utf8"), {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX },
}).outputText;
new Function("require", "module", "exports", pivotCode)(require, pivotModule, pivotModule.exports);

// Render the real component with seeded IPC state; no browser or extra test framework.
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
  const mod = { exports: {} };
  const icons = new Proxy({}, { get: () => () => null });
  new Function("require", "module", "exports", compiled)(
    name => name === "react" ? react : name === "lucide-react" ? icons : name === "./BoardBuilder" ? boardModule.exports : name === "./PivotFinder" ? pivotModule.exports : require(name), mod, mod.exports,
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
    if (pinnedComp) assert.ok(result.html.includes(pinnedComp.title));
  }
});

test("items and calibration tabs render with the same hook order", () => {
  const { hooks } = render(snapshot);
  for (const tab of ["items", "calibrate"]) {
    const result = render(snapshot, tab);
    assert.deepEqual(result.hooks, hooks);
    assert.ok(result.html.length > 1000);
  }
  assert.match(render(snapshot, "items").html, /Ấn Phi Thường.*Chảo Vàng \+ Nước Mắt Nữ Thần/);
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
    assert.deepEqual(boardModule.exports.loadBoards("test"), [saved]);
    const { html } = render(snapshot, "board");
    assert.match(html, /Bàn thử/);
    assert.equal((html.match(/aria-label="Hàng \d, ô \d:/g) ?? []).length, 28);
    globalThis.localStorage = { getItem: () => JSON.stringify([{ ...saved, cells: [] }]) };
    assert.throws(() => boardModule.exports.loadBoards("test"), /không hợp lệ/);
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
  const { rankPivots } = pivotModule.exports;
  assert.deepEqual(rankPivots(data.comps, { champions: [], items: [], augments: [] }), []);
  const [result] = rankPivots([comp], { champions: [id, id], items: [item, item], augments: [augment] });
  assert.equal(result.score, 6);
  assert.deepEqual([result.champions, result.items, result.augments], [[id], [item], [augment]]);
});
