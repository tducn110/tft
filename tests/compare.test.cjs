const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const ts = require("typescript");
const React = require("react");
const { renderToStaticMarkup } = require("react-dom/server");
const catalog = require("../crates/tft-core/data/tft_vi_set19.json");

function loadTypeScript(path, overrides = {}) {
  const code = ts.transpileModule(readFileSync(path, "utf8"), {
    fileName: path,
    compilerOptions: {
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.CommonJS,
      jsx: ts.JsxEmit.ReactJSX,
    },
  }).outputText;
  const mod = { exports: {} };
  const localRequire = (specifier) => {
    if (Object.prototype.hasOwnProperty.call(overrides, specifier)) return overrides[specifier];
    return require(specifier);
  };
  new Function("require", "module", "exports", code)(localRequire, mod, mod.exports);
  return mod.exports;
}

const comparePath = join(__dirname, "../src/features/comps/compare.ts");
const compareModule = loadTypeScript(comparePath);
const componentPath = join(__dirname, "../src/features/comps/CompareComps.tsx");
const componentModule = loadTypeScript(componentPath, {
  react: React,
  "./compare": compareModule,
});

function unit(champion, stars, boardIndex, items = []) {
  return {
    apiName: champion.id,
    name: champion.name,
    cost: champion.cost,
    stars,
    boardIndex,
    items,
  };
}

test("composition comparison separates shared and exclusive core units and item builds", () => {
  const champions = catalog.champions.filter((champion) => champion.traits.length > 0);
  const [shared, onlyA, onlyB] = champions;
  assert.ok(shared && onlyA && onlyB, "Set 19 catalog must contain at least three trait-bearing champions");

  const a = {
    ...catalog.comps[0],
    slug: "comparison-a",
    coreUnits: [
      unit(shared, 2, 3, [{ id: "item-a", name: "Item A" }]),
      unit(onlyA, 2, 4),
    ],
  };
  const b = {
    ...catalog.comps[1],
    slug: "comparison-b",
    coreUnits: [
      unit(shared, 3, 10, [{ id: "item-b", name: "Item B" }]),
      unit(onlyB, 2, 11),
    ],
  };

  const result = compareModule.compareCompositions(a, b, catalog);
  assert.equal(result.core.shared.length, 1);
  assert.equal(result.core.shared[0].apiName, shared.id);
  assert.deepEqual(result.core.onlyA.map((entry) => entry.apiName), [onlyA.id]);
  assert.deepEqual(result.core.onlyB.map((entry) => entry.apiName), [onlyB.id]);
  assert.deepEqual(result.core.shared[0].onlyAItems, ["Item A"]);
  assert.deepEqual(result.core.shared[0].onlyBItems, ["Item B"]);
  assert.equal(result.core.costA, shared.cost + onlyA.cost);
  assert.equal(result.core.costB, shared.cost + onlyB.cost);
  assert.equal(result.positioningDifferences.length, 1);
});

test("comparison counts core traits and compares early units and augments accent-insensitively", () => {
  const [shared, onlyA, onlyB] = catalog.champions.filter((champion) => champion.traits.length > 0);
  const a = {
    ...catalog.comps[0],
    coreUnits: [unit(shared, 2, 0), unit(onlyA, 2, 1)],
    earlyUnits: [unit(onlyA, 1, null)],
    augments: ["Thợ Rèn Gậy II", "Lõi A"],
  };
  const b = {
    ...catalog.comps[1],
    coreUnits: [unit(shared, 2, 0), unit(onlyB, 2, 1)],
    earlyUnits: [unit(onlyA, 1, null)],
    augments: ["Tho Ren Gay II", "Lõi B"],
  };

  const result = compareModule.compareCompositions(a, b, catalog);
  assert.ok(result.traits.some((trait) => shared.traits.includes(trait.name) && trait.countA >= 1 && trait.countB >= 1));
  assert.deepEqual(result.early.shared, [onlyA.name]);
  assert.deepEqual(result.augments.shared, ["Thợ Rèn Gậy II"]);
  assert.deepEqual(result.augments.onlyA, ["Lõi A"]);
  assert.deepEqual(result.augments.onlyB, ["Lõi B"]);
});

test("comparison panel renders two selectors and states its limits", () => {
  const html = renderToStaticMarkup(
    React.createElement(componentModule.default, { catalog }),
  );
  assert.match(html, /So sánh hai đội hình/);
  assert.match(html, /aria-label="Đội hình A"/);
  assert.match(html, /aria-label="Đội hình B"/);
  assert.match(html, /không dự đoán bài nào thắng/);
});
