const assert = require("node:assert/strict");
const { existsSync, readFileSync } = require("node:fs");
const { dirname, join, resolve } = require("node:path");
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
  const localRequire = (spec) => {
    if (spec.startsWith("./") || spec.startsWith("../")) {
      const base = resolve(dirname(absPath), spec);
      for (const ext of ["", ".ts", ".tsx"]) {
        if (existsSync(base + ext)) return loadTs(base + ext);
      }
    }
    return require(spec);
  };
  new Function("require", "module", "exports", code)(localRequire, mod, mod.exports);
  return mod.exports;
}

const dataState = loadTs(join(__dirname, "../src/lib/dataState.ts"));
const {
  DATA_STATUS_META,
  DEFAULT_PLAYER_IDENTITY,
  UNKNOWN_DISPLAY,
  deriveDecisionRecommendations,
  formatObservedNumber,
  formatPlayerRank,
  formatRound,
  normalizeSnapshot,
  resolveGlobalStatus,
  resolveOpponentScouting,
  resolvePlayerIdentity,
} = dataState;

const rect = { x: 0, y: 0, w: 0.1, h: 0.1 };
const baseCalibration = {
  offsetX: 0, offsetY: 0, scaleX: 1, scaleY: 1,
  stage: rect, gold: rect, level: rect,
  shopSlots: Array(5).fill(rect),
  augmentSlots: Array(3).fill(rect),
};

function makeSnapshot(overrides = {}) {
  const base = {
    state: {
      source: "live",
      connected: true,
      liveApiConnected: true,
      ocrActive: true,
      windowAttached: true,
      windowSize: [1920, 1080],
      gameTimeSecs: 495,
      round: { stage: 3, round: 2 },
      gold: 46,
      hp: 76,
      level: 6,
      shop: [],
      augments: [],
      ocrLatencyMs: 85,
      board: {
        occupiedHexes: [{ index: 4, stars: 2 }],
        benchSlots: [{ index: 0, stars: 1 }],
        observedTraits: [{ id: "DA_KDA19", name: "K/DA", iconUrl: "", count: 3 }],
        inspectedUnit: { apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4 },
        knownUnits: [{ apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4 }],
        positioning: null,
      },
    },
    economy: {
      action: "save",
      actionLabel: "Giữ vàng lên mốc 50",
      reason: "Còn thiếu 4 vàng để đạt mốc lợi tức 50.",
      tempoNote: "Vòng 3-2 ổn định",
      nextInterestThreshold: 50,
      goldToInterest: 4,
    },
    rollOdds: { level: 6, odds: [30, 40, 25, 5, 0] },
    pinnedComp: null,
    suggestedComps: [],
    clickThrough: false,
    debugBoxes: false,
    calibration: baseCalibration,
  };
  return {
    ...base,
    ...overrides,
    state: {
      ...base.state,
      ...(overrides.state ?? {}),
    },
    economy: {
      ...base.economy,
      ...(overrides.economy ?? {}),
    },
  };
}

test("defines metadata and labels for all 7 DataStatus states", () => {
  const expected = ["recognized", "uncertain", "missing", "stale", "failed", "manual", "demo"];
  assert.deepEqual(Object.keys(DATA_STATUS_META).sort(), [...expected].sort());
  for (const key of expected) {
    const meta = DATA_STATUS_META[key];
    assert.ok(meta.label.length > 0, `missing label for ${key}`);
    assert.ok(meta.shortLabel.length > 0, `missing shortLabel for ${key}`);
    assert.ok(meta.description.length > 0, `missing description for ${key}`);
  }
});

test("resolves all 7 DataStatus states accurately across global and field layers", () => {
  // 1. recognized
  const liveOk = normalizeSnapshot(makeSnapshot(), data);
  assert.equal(liveOk.globalStatus, "recognized");
  assert.equal(liveOk.gold.status, "recognized");
  assert.equal(liveOk.gold.display, "46");

  // 2. demo
  const demoSnap = normalizeSnapshot(makeSnapshot({ state: { source: "mock", liveApiConnected: false, ocrActive: false, ocrLatencyMs: 0 } }), data);
  assert.equal(demoSnap.globalStatus, "demo");
  assert.match(demoSnap.sourceLabel, /DEMO 3-2/);
  assert.equal(demoSnap.gold.status, "demo");
  assert.equal(demoSnap.board.status, "demo");

  // 3. missing
  const nullState = normalizeSnapshot(null, data);
  assert.equal(nullState.globalStatus, "missing");
  assert.equal(nullState.gold.display, UNKNOWN_DISPLAY);

  // 4. failed (status error & OCR engine not ready)
  const failedMsg = resolveGlobalStatus(makeSnapshot(), { statusMsg: "Lỗi đọc OCR từ cửa sổ game" });
  assert.equal(failedMsg.status, "failed");
  const failedDiag = resolveGlobalStatus(makeSnapshot(), {
    diag: {
      windowFound: true, windowSize: [1920, 1080], engineReady: false, latencyMs: 0,
      stageText: "", goldText: "", levelText: "", shopTexts: [], augmentTexts: [], message: "Engine init error",
    },
  });
  assert.equal(failedDiag.status, "failed");

  // 5. stale (explicit option and high latency)
  const staleOpt = normalizeSnapshot(makeSnapshot(), data, { stale: true });
  assert.equal(staleOpt.globalStatus, "stale");
  assert.equal(staleOpt.gold.status, "stale");
  const staleLatency = normalizeSnapshot(makeSnapshot({ state: { ocrLatencyMs: 3200 } }), data);
  assert.equal(staleLatency.globalStatus, "stale");
  assert.equal(staleLatency.ocrLatencyMs.status, "stale");

  // 6. uncertain (connected without Live API or OCR, plus unmatched shop/augment text)
  const weakGlobal = resolveGlobalStatus(makeSnapshot({ state: { liveApiConnected: false, ocrActive: false } }));
  assert.equal(weakGlobal.status, "uncertain");

  // 7. manual (manual overrides & edited opponents)
  const manualState = normalizeSnapshot(makeSnapshot(), data, {
    manualOverrides: { gold: 52, hp: 60, level: 7, stage: 4, round: 1 },
    opponentEntries: [{
      id: "opp-1", name: "Nhà 1", hp: 72, level: 7, traits: ["K/DA"], contested: true, note: "Cùng bài", status: "manual",
    }],
  });
  assert.equal(manualState.gold.status, "manual");
  assert.equal(manualState.gold.display, "52");
  assert.equal(manualState.round.status, "manual");
  assert.equal(manualState.round.display, "4-1");
  assert.equal(manualState.opponents.status, "manual");
});

test("OCR empty/disconnected state displays '--', never '0', and emits honest guidance", () => {
  assert.equal(formatObservedNumber(null), "--");
  assert.equal(formatObservedNumber(undefined), "--");
  assert.equal(formatObservedNumber(Number.NaN), "--");
  assert.equal(formatObservedNumber(0), "0");
  assert.equal(formatRound({ stage: 0, round: 0 }), "--");

  const emptySnap = makeSnapshot({
    state: {
      source: "live",
      connected: false,
      liveApiConnected: false,
      ocrActive: false,
      windowAttached: false,
      round: { stage: 0, round: 0 },
      gold: null,
      hp: null,
      level: null,
      shop: [],
      augments: [],
      board: { occupiedHexes: [], benchSlots: [], observedTraits: [], inspectedUnit: null, knownUnits: [], positioning: null },
    },
    rollOdds: null,
  });

  const defaultPlaceholders = Array.from({ length: 7 }, (_, i) => ({
    id: `opp-${i + 1}`, name: `Đối thủ ${i + 1}`, hp: null, level: null, traits: [], contested: false, note: "", status: "missing",
  }));
  const norm = normalizeSnapshot(emptySnap, data, { opponentEntries: defaultPlaceholders });
  assert.equal(norm.globalStatus, "missing");
  assert.equal(norm.gold.display, "--");
  assert.equal(norm.hp.display, "--");
  assert.equal(norm.level.display, "--");
  assert.equal(norm.round.display, "--");
  assert.notEqual(norm.gold.display, "0");
  assert.notEqual(norm.hp.display, "0");
  assert.notEqual(norm.level.display, "0");
  assert.equal(norm.shop.status, "missing");
  assert.equal(norm.augments.status, "missing");
  assert.equal(norm.board.status, "missing");
  assert.equal(norm.opponents.status, "missing");

  const recs = deriveDecisionRecommendations(emptySnap, null);
  assert.equal(recs.length, 1);
  assert.equal(recs[0].id, "waiting-for-match");
  assert.equal(recs[0].status, "missing");
  for (const item of recs[0].supportingData) {
    assert.equal(item.value, "--");
  }
});

test("OCR uncertain state flags unidentified occupied hexes, null-count traits, and unmatched OCR text", () => {
  const uncertainSnap = makeSnapshot({
    state: {
      shop: [
        { slot: 0, rawText: "Ahr1??", matchedChampion: null, matchedApiName: null, iconUrl: "", cost: null, shouldBuy: false, highlightReason: null },
        { slot: 1, rawText: "", matchedChampion: null, matchedApiName: null, iconUrl: "", cost: null, shouldBuy: false, highlightReason: null },
      ],
      augments: [
        { slot: 0, rawText: "Loi La 123", matchedAugment: null, iconUrl: "", tier: null, rarity: "", description: "", recommended: false, reason: null },
      ],
      board: {
        occupiedHexes: [{ index: 10, stars: 2 }],
        benchSlots: [],
        observedTraits: [{ id: "DA_KDA19", name: "K/DA", iconUrl: "", count: null }],
        inspectedUnit: null,
        knownUnits: [],
        positioning: null,
      },
    },
  });

  const norm = normalizeSnapshot(uncertainSnap, data);
  assert.equal(norm.shop.items[0].status, "uncertain");
  assert.equal(norm.shop.items[1].status, "missing");
  assert.equal(norm.shop.status, "uncertain");
  assert.equal(norm.augments.items[0].status, "uncertain");
  assert.equal(norm.augments.status, "uncertain");
  assert.equal(norm.board.observedTraits[0].status, "uncertain");
  assert.equal(norm.board.observedTraits[0].count, null);
  assert.equal(norm.board.status, "uncertain");
});

test("stale state never masquerades as fresh recognized live telemetry", () => {
  const snap = makeSnapshot({
    pinnedComp: data.comps[0],
  });
  const norm = normalizeSnapshot(snap, data, { stale: true });
  assert.equal(norm.globalStatus, "stale");
  assert.equal(norm.round.status, "stale");
  assert.equal(norm.gold.status, "stale");
  assert.equal(norm.hp.status, "stale");
  assert.equal(norm.level.status, "stale");
  assert.equal(norm.board.status, "stale");

  const recs = deriveDecisionRecommendations(snap, data.comps[0], undefined, { stale: true });
  const econRec = recs.find((r) => r.id.startsWith("economy-"));
  assert.ok(econRec);
  assert.equal(econRec.status, "stale");
});

test("deriveDecisionRecommendations produces 5-part cards, handles manual Contest/Avoid, and never fabricates combat stats", () => {
  const compA = data.comps[0];
  const compB = data.comps[1];
  const richSnap = makeSnapshot({
    pinnedComp: compA,
    economy: {
      action: "stabilize",
      actionLabel: "Roll ổn định ngay",
      reason: "Máu thấp 22 HP ở vòng 4-1, cần nâng chủ lực 2 sao.",
      tempoNote: "Vòng 4-1 ngưỡng roll cấp 8",
      nextInterestThreshold: 30,
      goldToInterest: 0,
    },
    state: {
      round: { stage: 4, round: 1 },
      gold: 34,
      hp: 22,
      level: 8,
      shop: [
        { slot: 0, rawText: "Ahri", matchedChampion: "Ahri", matchedApiName: "DA_19_Ahri", iconUrl: "", cost: 4, shouldBuy: true, highlightReason: "Tướng chủ lực đội hình" },
      ],
      board: {
        occupiedHexes: [{ index: 0, stars: 2 }, { index: 4, stars: 1 }],
        benchSlots: [],
        observedTraits: [{ id: "DA_KDA19", name: "K/DA", iconUrl: "", count: 3 }],
        inspectedUnit: { apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4 },
        knownUnits: [{ apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4 }],
        positioning: {
          matchedCount: 1,
          targetCount: 3,
          misplacedIndices: [0],
          summary: "Khớp 1/3 ô · 1 tướng đặt lệch vị trí mẫu",
          markers: [],
        },
      },
    },
    suggestedComps: [{
      ...compB,
      score: 9,
      matchedUnits: ["Akali", "Neeko"],
      matchedOwnedUnits: ["Akali", "Neeko"],
      matchedShopUnits: ["Lillia"],
      matchedTraits: ["K/DA", "Vệ Binh"],
    }],
  });

  // Without manual scouting -> honest contest-unavailable
  const noScout = deriveDecisionRecommendations(richSnap, compA);
  const actionsNoScout = new Set(noScout.map((r) => r.action));
  assert.ok(actionsNoScout.has("Stabilize"));
  assert.ok(actionsNoScout.has("Roll"));
  assert.ok(actionsNoScout.has("Pivot"));
  assert.ok(actionsNoScout.has("Contest"));
  const unavailable = noScout.find((r) => r.id === "contest-unavailable");
  assert.ok(unavailable);
  assert.equal(unavailable.status, "missing");

  // With 2 contested manual opponents -> high-priority manual Contest card
  const withScout = deriveDecisionRecommendations(richSnap, compA, {
    opponentEntries: [
      { id: "opp-1", name: "Nhà A", hp: 70, level: 8, traits: ["K/DA"], contested: true, status: "manual" },
      { id: "opp-2", name: "Nhà B", hp: 65, level: 8, traits: ["K/DA"], contested: true, status: "manual" },
    ],
  });
  const contestRec = withScout.find((r) => r.id === "contest-manual");
  assert.ok(contestRec);
  assert.equal(contestRec.status, "manual");
  assert.equal(contestRec.priority, "high");
  assert.ok(contestRec.supportingData.some((d) => d.value.includes("Nhà A") && d.value.includes("Nhà B")));

  // Verify mandatory 5-part structure and zero fabricated DPS / win-rate / combat-strength numbers
  for (const rec of [...noScout, ...withScout]) {
    assert.ok(rec.action && rec.title.trim().length > 0, `missing action/title in ${rec.id}`);
    assert.ok(rec.reasoning.trim().length > 0, `missing reasoning in ${rec.id}`);
    assert.ok(Array.isArray(rec.supportingData) && rec.supportingData.length > 0, `missing supportingData in ${rec.id}`);
    assert.ok(Array.isArray(rec.changeConditions) && rec.changeConditions.length > 0, `missing changeConditions in ${rec.id}`);
    assert.ok(rec.status in DATA_STATUS_META, `invalid status in ${rec.id}`);
    assert.ok(rec.confidenceNote.trim().length > 0, `missing confidenceNote in ${rec.id}`);

    const blob = [rec.title, rec.reasoning, rec.confidenceNote, ...rec.supportingData.map((d) => `${d.label}:${d.value}`)].join(" ");
    assert.doesNotMatch(blob, /\bDPS\b/i, `fabricated DPS found in ${rec.id}`);
    assert.doesNotMatch(blob, /win\s*rate|\d+(\.\d+)?%\s*(thắng|top\s*4)/i, `fabricated win rate found in ${rec.id}`);
    assert.doesNotMatch(blob, /sức mạnh( bàn| giao tranh)?\s*[:=]?\s*\d+/i, `fabricated combat strength found in ${rec.id}`);
  }
});

test("resolves default pinned Riot identity (tducn#2111 · vn2) and merges real lobbyPlayers with manual scouting notes", () => {
  assert.equal(DEFAULT_PLAYER_IDENTITY.riotId, "tducn#2111");
  assert.equal(DEFAULT_PLAYER_IDENTITY.region, "vn2");
  assert.equal(resolvePlayerIdentity(null).riotId, "tducn#2111");

  const rankedPlayer = {
    ...DEFAULT_PLAYER_IDENTITY,
    source: "riot_api",
    tier: "DIAMOND",
    rank: "II",
    leaguePoints: 48,
    apiKeyConfigured: true,
  };
  assert.equal(formatPlayerRank(rankedPlayer), "DIAMOND II · 48 LP");

  const lobbySnap = makeSnapshot({
    state: {
      player: rankedPlayer,
      lobbyPlayers: [
        { riotId: "tducn#2111", isSelf: true, isDead: false, level: 7, source: "live_api" },
        { riotId: "RivalOne#VN2", isSelf: false, isDead: false, level: 8, source: "live_api" },
        { riotId: "ElimPlayer#VN2", isSelf: false, isDead: true, level: 6, source: "riot_spectator" },
      ],
    },
  });

  const merged = resolveOpponentScouting(lobbySnap, [
    { id: "lobby-tducn#2111", name: "tducn#2111", hp: null, level: null, traits: [], contested: true, note: "", status: "manual" },
    { id: "lobby-rivalone#vn2", name: "RivalOne#VN2", hp: 64, level: 8, traits: ["K/DA"], contested: true, note: "Chơi chung Ahri", status: "manual" },
  ]);
  assert.equal(merged.status, "recognized");
  assert.equal(merged.items.length, 3);
  assert.equal(merged.items[0].isSelf, true);
  assert.equal(merged.items[0].contested, false, "self player must never be flagged contested");
  assert.equal(merged.items[1].contested, true);
  assert.equal(merged.items[1].hp, 64);
  assert.deepEqual(merged.items[1].traits, ["K/DA"]);
  assert.equal(merged.items[1].status, "manual");
  assert.equal(merged.items[1].lobbySource, "live_api");
  assert.equal(merged.items[2].isDead, true);
  assert.equal(merged.items[2].lobbySource, "riot_spectator");

  // OCR right-sidebar HP flows straight into opponent rows & Decision Support emits item-craft-guide.
  const ocrSnap = makeSnapshot({
    pinnedComp: data.comps[0],
    state: {
      lobbyPlayers: [
        { riotId: "RivalOCR", isSelf: false, isDead: false, hp: 58, level: null, source: "ocr_sidebar" },
      ],
      board: {
        occupiedHexes: [{ index: 4, stars: 2 }],
        benchSlots: [],
        observedTraits: [],
        inspectedUnit: null,
        knownUnits: [],
        itemBenchCount: 3,
        observedItems: [{ id: "TFT_Item_SpearOfShojin", name: "Ngọn Giáo Shojin", iconUrl: "", isComponent: false }],
        positioning: null,
      },
    },
  });
  const ocrOpps = resolveOpponentScouting(ocrSnap, []);
  assert.equal(ocrOpps.status, "recognized");
  assert.equal(ocrOpps.items[0].hp, 58);
  assert.match(ocrOpps.detail, /Overlay OCR cột 8 nhà/);

  const itemRecs = deriveDecisionRecommendations(ocrSnap, data.comps[0], {
    bagComponents: ["TFT_Item_BFSword", "TFT_Item_TearOfTheGoddess"],
    craftableItems: [{ id: "TFT_Item_SpearOfShojin", name: "Ngọn Giáo Shojin", isBis: true }],
  });
  const itemCard = itemRecs.find((r) => r.id === "item-craft-guide");
  assert.ok(itemCard);
  assert.equal(itemCard.priority, "high");
  assert.ok(itemCard.supportingData.some((d) => d.value.includes("3/10")));
  assert.ok(itemCard.supportingData.some((d) => d.value.includes("Ngọn Giáo Shojin")));

  // Wrong unit positioned on target hex must elevate positioning card to priority: "high"
  const wrongSnap = makeSnapshot({
    pinnedComp: data.comps[0],
    state: {
      board: {
        occupiedHexes: [{ index: 0, stars: 2 }],
        benchSlots: [],
        observedTraits: [],
        inspectedUnit: null,
        knownUnits: [],
        positioning: {
          matchedCount: 0,
          targetCount: 1,
          misplacedIndices: [],
          summary: "Sai tướng tại H1-Ô1: đang là Gnar, bài ghim cần Ahri",
          markers: [
            { boardIndex: 0, apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4, isCarry: true, occupied: true, matchStatus: "wrong_unit", detectedUnitName: "Gnar" },
          ],
        },
      },
    },
  });
  const wrongRec = deriveDecisionRecommendations(wrongSnap, data.comps[0]).find((r) => r.id === "board-positioning");
  assert.ok(wrongRec);
  assert.equal(wrongRec.priority, "high");
  assert.match(wrongRec.title, /Đặt sai tướng/);
});

test("honors per-field ObservationStatus provenance and board scanStatus isolation", () => {
  const provenanceSnap = makeSnapshot({
    state: {
      sessionId: 3,
      frameId: 42,
      matchPhase: "in_match",
      scene: "scouting_opponent",
      observations: {
        round: { value: { stage: 3, round: 2 }, source: "estimated", confidence: null, observedAtMs: 1000, frameId: 42, status: "estimated" },
        gold: { value: 39, source: "carry_forward", confidence: null, observedAtMs: 800, frameId: 42, status: "stale" },
        hp: { value: 76, source: "ocr", confidence: null, observedAtMs: 1000, frameId: 42, status: "observed" },
        level: { value: null, source: "ocr", confidence: null, observedAtMs: 1000, frameId: 42, status: "invalid" },
      },
      board: {
        occupiedHexes: [{ index: 4, stars: 2 }],
        benchSlots: [],
        observedTraits: [{ id: "DA_KDA19", name: "K/DA", iconUrl: "", count: 3 }],
        inspectedUnit: null,
        knownUnits: [{ apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4 }],
        positioning: null,
        scanStatus: "viewing_opponent",
        owner: "opponent_board",
      },
    },
  });

  const normalized = normalizeSnapshot(provenanceSnap, data);
  assert.equal(normalized.sessionId, 3);
  assert.equal(normalized.frameId, 42);
  assert.equal(normalized.matchPhase, "in_match");
  assert.equal(normalized.scene, "scouting_opponent");
  assert.equal(normalized.round.status, "uncertain");
  assert.equal(normalized.gold.status, "stale");
  assert.equal(normalized.gold.display, "39");
  assert.equal(normalized.hp.status, "recognized");
  assert.equal(normalized.level.status, "failed");
  assert.equal(normalized.level.display, UNKNOWN_DISPLAY);
  assert.equal(normalized.board.status, "uncertain");
  assert.match(normalized.board.detail, /soi nhà đối thủ/i);
});

test("exposes xp, roundTimerSecs, championCopies, and augmentHistory from snapshot", () => {
  const richSnap = makeSnapshot({
    state: {
      xpCurrent: 12,
      xpNeeded: 24,
      roundTimerSecs: 26,
      augmentHistory: ["Túi Đồ Cỡ Đại", "Thợ Rèn Gậy II"],
      observations: {
        round: { value: { stage: 3, round: 2 }, source: "ocr", confidence: null, observedAtMs: 1000, frameId: 5, status: "observed" },
        gold: { value: 46, source: "ocr", confidence: null, observedAtMs: 1000, frameId: 5, status: "observed" },
        hp: { value: 76, source: "live_client_api", confidence: null, observedAtMs: 1000, frameId: 5, status: "observed" },
        level: { value: 6, source: "ocr", confidence: null, observedAtMs: 1000, frameId: 5, status: "observed" },
        xp: { value: [12, 24], source: "ocr", confidence: null, observedAtMs: 1000, frameId: 5, status: "observed" },
      },
      board: {
        occupiedHexes: [{ index: 4, stars: 1 }],
        benchSlots: [{ index: 0, stars: 1 }],
        observedTraits: [],
        inspectedUnit: null,
        knownUnits: [{ apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4 }],
        championCopies: [{ apiName: "DA_19_Ahri", name: "Ahri", iconUrl: "", cost: 4, copies: 2, boardCount: 1, benchCount: 1, toNextStar: 1 }],
        positioning: null,
      },
    },
  });
  const norm = normalizeSnapshot(richSnap, data);
  assert.equal(norm.xp.display, "12/24");
  assert.equal(norm.xp.status, "recognized");
  assert.equal(norm.roundTimerSecs.display, "26s");
  assert.deepEqual(norm.augmentHistory, ["Túi Đồ Cỡ Đại", "Thợ Rèn Gậy II"]);
  assert.equal(norm.board.championCopies[0].copies, 2);
  assert.equal(norm.board.championCopies[0].toNextStar, 1);
});

test("economy decision card lists XP when read and states honestly when it is not", () => {
  const withXp = makeSnapshot({ pinnedComp: data.comps[0] });
  withXp.state.xpCurrent = 12;
  withXp.state.xpNeeded = 20;
  const card = deriveDecisionRecommendations(withXp, data.comps[0]).find((r) => r.id.startsWith("economy-"));
  assert.ok(card.supportingData.some((d) => d.label === "XP" && d.value === "12/20"));
  assert.match(card.confidenceNote, /kèm XP hiện có/);

  const noXp = makeSnapshot({ pinnedComp: data.comps[0] });
  const card2 = deriveDecisionRecommendations(noXp, data.comps[0]).find((r) => r.id.startsWith("economy-"));
  assert.ok(!card2.supportingData.some((d) => d.label === "XP"));
  assert.match(card2.confidenceNote, /chưa đọc được XP/);
});
