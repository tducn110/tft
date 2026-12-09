const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const ts = require("typescript");
const data = require("../crates/tft-core/data/tft_vi_set19.json");

function loadTs(absPath) {
  const code = ts.transpileModule(readFileSync(absPath, "utf8"), {
    fileName: absPath,
    compilerOptions: {
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.CommonJS,
    },
  }).outputText;
  const mod = { exports: {} };
  new Function("require", "module", "exports", code)(require, mod, mod.exports);
  return mod.exports;
}

const matchStats = loadTs(join(__dirname, "../src/lib/matchStats.ts"));
const {
  computeTacticsStats,
  findTargetParticipant,
  normalizeMatchToken,
  resolveCatalogChampion,
  resolveCatalogItem,
  resolveCatalogTrait,
} = matchStats;

const catalog = {
  patch: data.patch,
  setNumber: data.setNumber,
  totalChampions: data.champions.length,
  totalComps: data.comps.length,
  champions: data.champions,
  traits: data.traits,
  augments: data.augments,
  comps: data.comps,
  items: data.items.filter((i) => !i.isComponent),
  componentItems: data.items.filter((i) => i.isComponent),
};

function makeMatch(matchId, placement, extra = {}) {
  return {
    matchId,
    gameDatetime: 1796740264651,
    gameLengthSecs: extra.lengthSecs ?? 2100,
    queueId: 1100,
    tftSetNumber: 19,
    tftGameType: "standard",
    participants: [
      {
        puuid: "puuid-tducn",
        riotId: "tducn#2111",
        placement,
        level: extra.level ?? 8,
        goldLeft: 4,
        lastRound: 34,
        timeEliminated: 2050,
        totalDamageToPlayers: extra.damage ?? 120,
        playersEliminated: 2,
        win: placement === 1,
        augments: [],
        traits: extra.traits ?? [
          { name: "DA_Bodyguard19", numUnits: 2, style: 1, tierCurrent: 1, tierTotal: 3 },
          { name: "DA_Inactive19", numUnits: 1, style: 0, tierCurrent: 0, tierTotal: 3 },
        ],
        units: extra.units ?? [
          { characterId: "DA_19_Ahri", tier: 3, rarity: 3, itemNames: ["DA_SpearOfShojin", "DA_SpearOfShojin"] },
          { characterId: "DA_19_Ahri", tier: 2, rarity: 3, itemNames: [] },
        ],
      },
      {
        puuid: "puuid-other",
        riotId: "Other#VN2",
        placement: placement === 1 ? 2 : 1,
        level: 9,
        goldLeft: 0,
        lastRound: 35,
        timeEliminated: 2100,
        totalDamageToPlayers: 140,
        playersEliminated: 3,
        win: placement !== 1,
        augments: [],
        traits: [],
        units: [],
      },
    ],
  };
}

test("normalizeMatchToken strips Set 19 DA_/TFT prefixes and suffixes cleanly", () => {
  assert.equal(normalizeMatchToken("DA_19_Ahri"), "ahri");
  assert.equal(normalizeMatchToken("TFT19_Ahri"), "ahri");
  assert.equal(normalizeMatchToken("DA_Bodyguard19"), "bodyguard");
  assert.equal(normalizeMatchToken("DA_SpearOfShojin"), "spearofshojin");
  assert.equal(normalizeMatchToken("TFT_Item_BlueBuff"), "bluebuff");
  assert.ok(resolveCatalogChampion("DA_19_Ahri", catalog));
  assert.ok(resolveCatalogTrait("DA_Bodyguard19", catalog));
  assert.ok(resolveCatalogItem("DA_SpearOfShojin", catalog));
});

test("computeTacticsStats returns honest null metrics when games === 0", () => {
  const empty = computeTacticsStats([], "tducn#2111", catalog);
  assert.equal(empty.summary.games, 0);
  assert.equal(empty.summary.avgPlacement, null);
  assert.equal(empty.summary.top4Rate, null);
  assert.equal(empty.summary.winRate, null);
  assert.equal(empty.summary.avgLevel, null);
  assert.deepEqual(empty.summary.placementHistogram, [0, 0, 0, 0, 0, 0, 0, 0]);
  assert.equal(empty.unitStats.length, 0);
  assert.equal(empty.traitStats.length, 0);
  assert.equal(empty.itemStats.length, 0);
});

test("computeTacticsStats aggregates KPIs, placement histogram, active traits only, and per-match unit/item dedup", () => {
  const m1 = makeMatch("VN2_1", 1, { level: 9, damage: 150, lengthSecs: 2200 });
  const m2 = makeMatch("VN2_2", 5, {
    level: 7,
    damage: 70,
    lengthSecs: 1800,
    units: [{ characterId: "DA_19_Ahri", tier: 2, rarity: 3, itemNames: ["DA_SpearOfShojin"] }],
  });
  assert.equal(findTargetParticipant(m1, "tducn#2111")?.placement, 1);

  const stats = computeTacticsStats([m1, m2], "tducn#2111", catalog);
  assert.equal(stats.summary.games, 2);
  assert.equal(stats.summary.avgPlacement, 3);
  assert.equal(stats.summary.top4Count, 1);
  assert.equal(stats.summary.top4Rate, 50);
  assert.equal(stats.summary.winCount, 1);
  assert.equal(stats.summary.winRate, 50);
  assert.equal(stats.summary.avgLevel, 8);
  assert.equal(stats.summary.avgDamage, 110);
  assert.deepEqual(stats.summary.placementHistogram, [1, 0, 0, 0, 1, 0, 0, 0]);

  // Active traits only (style > 0)
  assert.equal(stats.traitStats.length, 1);
  assert.equal(stats.traitStats[0].games, 2);

  // Per-match unit dedup: 2 Ahri copies in m1 count as 1 game, 3-star in 1 of 2 games => 50%
  assert.equal(stats.unitStats.length, 1);
  assert.equal(stats.unitStats[0].games, 2);
  assert.equal(stats.unitStats[0].threeStarRate, 50);

  // Per-match item dedup: 2 Shojin copies in m1 count as 1 game
  assert.equal(stats.itemStats.length, 1);
  assert.equal(stats.itemStats[0].games, 2);
});

test("computeTacticsStats skips incomplete records with invalid placement (0 or >8)", () => {
  const valid = makeMatch("VN2_VALID", 3);
  const corrupt = makeMatch("VN2_ZERO", 0);
  const outOfRange = makeMatch("VN2_NINE", 9);
  const stats = computeTacticsStats([valid, corrupt, outOfRange], "tducn#2111", catalog);
  assert.equal(stats.matchedGames, 1);
  assert.equal(stats.summary.games, 1);
  assert.equal(stats.summary.avgPlacement, 3);
  assert.equal(stats.summary.winCount, 0);
});
