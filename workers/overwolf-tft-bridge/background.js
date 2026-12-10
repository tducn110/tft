// TFT Overlay VN — GEP bridge.
// Subscribes to Overwolf game events for TFT (game id 28164), merges info updates
// into a feature map, and POSTs the merged snapshot to the app's localhost ingest
// endpoint. The app treats the snapshot as authoritative for shop, board, bench,
// augments, vitals and lobby while it stays fresh (~5s without a post).

const ENDPOINT = "http://127.0.0.1:39393/gep";
const TFT_GAME_ID = 28164;
// Keep the feature list minimal: every subscribed feature costs provider work and
// POST bandwidth. `match_stats` is deliberately excluded (huge per-player payloads).
const FEATURES = [
  "store",
  "board",
  "bench",
  "carousel",
  "augments",
  "me",
  "match_info",
  "roster",
  "game_flow",
];

// feature -> { key: value } merged state, exactly the shape the Rust side parses.
const state = {};
let postTimer = null;

function postSnapshot() {
  fetch(ENDPOINT, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ snapshot: state }),
  }).catch(() => {
    // App not running / endpoint down — the next heartbeat retries.
  });
}

function schedulePost() {
  if (postTimer) return;
  postTimer = setTimeout(() => {
    postTimer = null;
    postSnapshot();
  }, 150);
}

function setRequiredFeatures(attempt) {
  overwolf.games.events.setRequiredFeatures(FEATURES, (info) => {
    if (info && info.success === false) {
      console.warn("[gep-bridge] setRequiredFeatures failed:", info.error);
      // Provider may not be ready yet on older clients — retry a few times.
      if (attempt < 10) setTimeout(() => setRequiredFeatures(attempt + 1), 3000);
      return;
    }
    console.log("[gep-bridge] required features registered:", info.supportedFeatures);
  });
}

overwolf.games.events.onInfoUpdates2.addListener((event) => {
  const feature = event && event.feature;
  const info = event && event.info;
  if (!feature || !info || typeof info !== "object") return;
  // info = { <group>: { <key>: <value> } }; flatten every group under the feature
  // so keys land at state[feature][key] regardless of the group name.
  const bucket = state[feature] || (state[feature] = {});
  for (const group of Object.values(info)) {
    if (group && typeof group === "object") {
      Object.assign(bucket, group);
    }
  }
  schedulePost();
});

// Heartbeat: reposts the full merged map so the app-side freshness TTL keeps
// renewing even when GEP goes quiet (planning phases emit few updates).
setInterval(postSnapshot, 1500);

setRequiredFeatures(0);
