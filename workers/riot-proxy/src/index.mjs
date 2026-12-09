// Cloudflare Worker proxy for TFT Overlay VN.
// Holds RIOT_API_KEY in server-side secret storage so distributed Windows binaries never contain a key.

const ACCOUNT_HOST = {
  vn2: "asia", sg2: "asia", tw2: "asia", th2: "asia", ph2: "asia", oc1: "asia", kr: "asia", jp1: "asia",
  na1: "americas", br1: "americas", la1: "americas", la2: "americas",
  euw1: "europe", eun1: "europe", tr1: "europe", ru: "europe", me1: "europe",
};

const MATCH_HOST = {
  vn2: "sea", sg2: "sea", tw2: "sea", th2: "sea", ph2: "sea", oc1: "sea",
  kr: "asia", jp1: "asia",
  na1: "americas", br1: "americas", la1: "americas", la2: "americas",
  euw1: "europe", eun1: "europe", tr1: "europe", ru: "europe", me1: "europe",
};

function jsonResponse(body, status = 200, maxAge = 0) {
  const headers = {
    "content-type": "application/json; charset=utf-8",
    "access-control-allow-origin": "*",
    "access-control-allow-methods": "GET, OPTIONS",
  };
  if (maxAge > 0) headers["cache-control"] = `public, max-age=${maxAge}`;
  return new Response(JSON.stringify(body), { status, headers });
}

function parseRiotId(raw) {
  const s = (raw || "").trim();
  const idx = s.lastIndexOf("#");
  if (idx <= 0 || idx === s.length - 1) return null;
  const gameName = s.slice(0, idx).trim();
  const tagLine = s.slice(idx + 1).trim();
  if (!gameName || !tagLine) return null;
  return { gameName, tagLine };
}

async function riotFetchJson(url, apiKey, ttlSeconds = 0) {
  const cache = ttlSeconds > 0 && typeof caches !== "undefined" ? caches.default : null;
  const cacheKey = cache ? new Request(url, { method: "GET" }) : null;
  if (cache && cacheKey) {
    const hit = await cache.match(cacheKey);
    if (hit) return { status: hit.status, data: await hit.json().catch(() => null), cached: true };
  }

  const resp = await fetch(url, {
    headers: { "X-Riot-Token": apiKey, "User-Agent": "tft-overlay-vn-proxy/0.3" },
  });
  const data = await resp.json().catch(() => null);

  if (cache && cacheKey && resp.status === 200 && data !== null) {
    const toCache = new Response(JSON.stringify(data), {
      status: 200,
      headers: {
        "content-type": "application/json; charset=utf-8",
        "cache-control": `public, max-age=${ttlSeconds}`,
      },
    });
    await cache.put(cacheKey, toCache);
  }
  return { status: resp.status, data, cached: false };
}

export default {
  async fetch(request, env) {
    if (request.method === "OPTIONS") return new Response(null, { status: 204, headers: {
      "access-control-allow-origin": "*",
      "access-control-allow-methods": "GET, OPTIONS",
      "access-control-allow-headers": "content-type",
    } });
    if (request.method !== "GET") return jsonResponse({ error: "Method not allowed" }, 405);

    const url = new URL(request.url);
    if (url.pathname === "/health" || url.pathname === "/") {
      return jsonResponse({ ok: true, keyConfigured: Boolean(env?.RIOT_API_KEY?.trim()) }, 200);
    }

    if (url.pathname !== "/v1/player" && url.pathname !== "/v1/matches") {
      return jsonResponse({ error: "Not found" }, 404);
    }

    if (env?.RIOT_LIMITER) {
      const ip = request.headers.get("cf-connecting-ip") || "unknown";
      const weight = url.pathname === "/v1/matches" ? 5 : 1;
      const [globalLimit, ipLimit] = await Promise.all([
        env.RIOT_LIMITER.limit({ key: "all", delta: weight }),
        env.RIOT_LIMITER.limit({ key: ip, delta: weight }),
      ]);
      if (!globalLimit.success || !ipLimit.success) {
        return jsonResponse({ error: "Proxy đang giới hạn lưu lượng; vui lòng thử lại sau một phút." }, 429);
      }
    }

    const apiKey = (env?.RIOT_API_KEY || "").trim();
    if (!apiKey) {
      return jsonResponse({ error: "Proxy chưa cấu hình RIOT_API_KEY secret" }, 503);
    }

    const region = (url.searchParams.get("region") || "vn2").trim().toLowerCase();
    const accountHost = ACCOUNT_HOST[region];
    const matchHost = MATCH_HOST[region];
    if (!accountHost || !matchHost) {
      return jsonResponse({ error: `Máy chủ không được hỗ trợ: ${region}` }, 400);
    }

    const parsed = parseRiotId(url.searchParams.get("riotId") || "");
    if (!parsed) {
      return jsonResponse({ error: "Thiếu hoặc sai định dạng riotId (ví dụ: tducn#2111)" }, 400);
    }

    const accUrl = `https://${accountHost}.api.riotgames.com/riot/account/v1/accounts/by-riot-id/${encodeURIComponent(parsed.gameName)}/${encodeURIComponent(parsed.tagLine)}`;
    const acc = await riotFetchJson(accUrl, apiKey, 300);
    if (acc.status !== 200 || !acc.data?.puuid) {
      return jsonResponse(
        { error: acc.data?.status?.message || `Account-v1 HTTP ${acc.status}` },
        acc.status === 404 ? 404 : acc.status === 429 ? 429 : acc.status === 401 || acc.status === 403 ? 502 : 502,
      );
    }
    const puuid = acc.data.puuid;
    const canonRiotId = `${acc.data.gameName || parsed.gameName}#${acc.data.tagLine || parsed.tagLine}`;

    if (url.pathname === "/v1/player") {
      const leagueUrl = `https://${region}.api.riotgames.com/tft/league/v1/by-puuid/${encodeURIComponent(puuid)}`;
      const specUrl = `https://${region}.api.riotgames.com/lol/spectator/tft/v5/active-games/by-puuid/${encodeURIComponent(puuid)}`;
      const [league, spec] = await Promise.all([
        riotFetchJson(leagueUrl, apiKey, 180),
        riotFetchJson(specUrl, apiKey, 30),
      ]);
      if (league.status !== 200 && league.status !== 404) {
        return jsonResponse({ error: league.data?.status?.message || `TFT-League-v1 HTTP ${league.status}` }, league.status === 429 ? 429 : 502);
      }
      return jsonResponse(
        {
          account: acc.data,
          league: league.status === 200 ? league.data : [],
          spectatorStatus: spec.status,
          spectator: spec.status === 200 ? spec.data : null,
        },
        200,
        30,
      );
    }

    if (url.pathname === "/v1/matches") {
      const rawCount = Number.parseInt(url.searchParams.get("count") || "10", 10);
      const count = Number.isFinite(rawCount) ? Math.min(10, Math.max(1, rawCount)) : 10;
      const exclude = new Set(
        (url.searchParams.get("exclude") || "")
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean),
      );

      const idsUrl = `https://${matchHost}.api.riotgames.com/tft/match/v1/matches/by-puuid/${encodeURIComponent(puuid)}/ids?start=0&count=${count}`;
      const idsRes = await riotFetchJson(idsUrl, apiKey, 120);
      if (idsRes.status !== 200 || !Array.isArray(idsRes.data)) {
        return jsonResponse({ error: idsRes.data?.status?.message || `TFT-Match-v1 IDs HTTP ${idsRes.status}` }, idsRes.status === 429 ? 429 : 502);
      }

      const matchIds = idsRes.data.filter((id) => typeof id === "string");
      const matches = [];
      let rateLimited = false;

      for (const matchId of matchIds) {
        if (exclude.has(matchId)) continue;
        const mUrl = `https://${matchHost}.api.riotgames.com/tft/match/v1/matches/${encodeURIComponent(matchId)}`;
        const mRes = await riotFetchJson(mUrl, apiKey, 86400);
        if (mRes.status === 429) {
          rateLimited = true;
          break;
        }
        if (mRes.status === 200 && mRes.data) {
          matches.push({ matchId, raw: mRes.data });
        }
      }

      return jsonResponse({ puuid, riotId: canonRiotId, matchIds, matches, rateLimited }, 200, 60);
    }

    return jsonResponse({ error: "Not found" }, 404);
  },
};
