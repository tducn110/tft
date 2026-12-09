const assert = require("node:assert/strict");
const { test } = require("node:test");
const { pathToFileURL } = require("node:url");
const { join } = require("node:path");

async function loadWorker() {
  const mod = await import(pathToFileURL(join(__dirname, "../workers/riot-proxy/src/index.mjs")).href);
  return mod.default;
}

test("riot-proxy /health reports keyConfigured without leaking secret", async () => {
  const worker = await loadWorker();
  const res = await worker.fetch(new Request("https://proxy.example/health"), { RIOT_API_KEY: "RGAPI-secret" });
  assert.equal(res.status, 200);
  const body = await res.json();
  assert.deepEqual(body, { ok: true, keyConfigured: true });
  assert.equal(JSON.stringify(body).includes("RGAPI"), false);
});

test("riot-proxy handles preflight and blocks over-budget public traffic", async () => {
  const worker = await loadWorker();
  const preflight = await worker.fetch(new Request("https://proxy.example/v1/player", { method: "OPTIONS" }), {});
  assert.equal(preflight.status, 204);
  assert.equal(await preflight.text(), "");

  const limiter = { limit: async () => ({ success: false }) };
  const res = await worker.fetch(new Request("https://proxy.example/v1/player?riotId=tducn%232111&region=vn2"), {
    RIOT_API_KEY: "RGAPI-test",
    RIOT_LIMITER: limiter,
  });
  assert.equal(res.status, 429);
});

test("riot-proxy validates missing secret, bad region, and bad riotId", async () => {
  const worker = await loadWorker();
  const r503 = await worker.fetch(new Request("https://proxy.example/v1/player?riotId=tducn%232111&region=vn2"), {});
  assert.equal(r503.status, 503);

  const r400Region = await worker.fetch(new Request("https://proxy.example/v1/player?riotId=tducn%232111&region=mars"), { RIOT_API_KEY: "RGAPI-test" });
  assert.equal(r400Region.status, 400);

  const r400Id = await worker.fetch(new Request("https://proxy.example/v1/player?riotId=nohash&region=vn2"), { RIOT_API_KEY: "RGAPI-test" });
  assert.equal(r400Id.status, 400);
});

test("riot-proxy /v1/player aggregates account-v1, tft-league-v1, and graceful 403 spectator", async () => {
  const worker = await loadWorker();
  const origFetch = globalThis.fetch;
  const calls = [];
  globalThis.fetch = async (url, init) => {
    calls.push({ url: String(url), token: init?.headers?.["X-Riot-Token"] });
    if (String(url).includes("/riot/account/v1/")) {
      return new Response(JSON.stringify({ puuid: "p-1", gameName: "tducn", tagLine: "2111" }), { status: 200 });
    }
    if (String(url).includes("/tft/league/v1/")) {
      return new Response(JSON.stringify([{ queueType: "RANKED_TFT", tier: "GOLD", rank: "II", leaguePoints: 15, wins: 28, losses: 19 }]), { status: 200 });
    }
    return new Response(JSON.stringify({ status: { status_code: 403 } }), { status: 403 });
  };
  try {
    const res = await worker.fetch(new Request("https://proxy.example/v1/player?riotId=tducn%232111&region=vn2"), { RIOT_API_KEY: "RGAPI-live" });
    assert.equal(res.status, 200);
    const body = await res.json();
    assert.equal(body.account.puuid, "p-1");
    assert.equal(body.league[0].tier, "GOLD");
    assert.equal(body.spectatorStatus, 403);
    assert.equal(body.spectator, null);
    assert.ok(calls.every((c) => c.token === "RGAPI-live"));
  } finally {
    globalThis.fetch = origFetch;
  }
});

test("riot-proxy /v1/matches routes vn2 to sea and skips excluded cached IDs", async () => {
  const worker = await loadWorker();
  const origFetch = globalThis.fetch;
  const seenUrls = [];
  globalThis.fetch = async (url) => {
    seenUrls.push(String(url));
    if (String(url).includes("/riot/account/v1/")) {
      return new Response(JSON.stringify({ puuid: "p-1", gameName: "tducn", tagLine: "2111" }), { status: 200 });
    }
    if (String(url).includes("/ids?")) {
      return new Response(JSON.stringify(["VN2_1", "VN2_2"]), { status: 200 });
    }
    return new Response(JSON.stringify({ info: { tft_set_number: 19, participants: [] } }), { status: 200 });
  };
  try {
    const res = await worker.fetch(
      new Request("https://proxy.example/v1/matches?riotId=tducn%232111&region=vn2&count=5&exclude=VN2_1"),
      { RIOT_API_KEY: "RGAPI-live" },
    );
    assert.equal(res.status, 200);
    const body = await res.json();
    assert.deepEqual(body.matchIds, ["VN2_1", "VN2_2"]);
    assert.equal(body.matches.length, 1);
    assert.equal(body.matches[0].matchId, "VN2_2");
    assert.ok(seenUrls.some((u) => u.startsWith("https://sea.api.riotgames.com/tft/match/v1/matches/by-puuid/p-1/ids")));
    assert.ok(!seenUrls.some((u) => u.endsWith("/VN2_1")));
  } finally {
    globalThis.fetch = origFetch;
  }
});
