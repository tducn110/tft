//! Overwolf GEP (Game Events Provider) snapshot ingestion.
//!
//! A companion Overwolf plugin forwards `overwolf.games.events` info updates for
//! game 28164 (TFT) to the app's localhost ingest endpoint as a merged
//! `{ "snapshot": { "<feature>": { "<key>": <value> } } }` map. This module parses
//! that map into typed state and resolves `DA_*` unit ids against the bundled
//! catalog, so shop, board, bench, augments and player vitals do not depend on OCR.
//!
//! Augment data note: Riot ToS prohibits displaying GEP-sourced augment data in
//! third-party apps; this module still ingests it because the app owner accepted
//! that risk explicitly. Everything else here is regular board/shop/bench data.

use crate::data::TftCatalog;
use crate::types::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

/// Overwolf game id for Teamfight Tactics (TFT PBE is 28162).
pub const GEP_TFT_GAME_ID: u64 = 28164;

/// Localhost port the ingest endpoint listens on; the bridge plugin posts here.
pub const GEP_INGEST_PORT: u16 = 39393;

/// How long a pushed snapshot stays usable without a refresh. The plugin reposts
/// the full feature map every ~1.5s, so 5s only trips when the bridge is dead.
pub const GEP_SNAPSHOT_MAX_AGE_MS: u64 = 5_000;

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// One board/bench/shop/carousel unit reported by GEP (`DA_*` api id + star level + items).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GepUnit {
    pub api_name: String,
    pub level: u8,
    pub items: [String; 3],
    pub traits: Vec<String>,
}

impl GepUnit {
    fn is_empty(&self) -> bool {
        self.api_name.is_empty()
    }

    fn parse(value: &Value) -> Self {
        let Some(obj) = value.as_object() else {
            return Self::default();
        };
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        // A purchased shop slot is reported as "Sold"/"DA_Sold"; treat it as empty.
        let api_name = if name
            .rsplit('_')
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("sold"))
        {
            String::new()
        } else {
            name
        };
        let level = obj
            .get("level")
            .map(|v| match v {
                Value::String(s) => s.trim().parse::<u8>().unwrap_or(0),
                Value::Number(n) => n.as_u64().unwrap_or(0) as u8,
                _ => 0,
            })
            .unwrap_or(0)
            .clamp(1, 3);
        let item = |key: &str| {
            obj.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let traits = obj
            .get("traits")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        Self {
            api_name,
            level,
            items: [item("item_1"), item("item_2"), item("item_3")],
            traits,
        }
    }
}

/// Item stack on the item bench (`bench.item_bench`), e.g. `DA_Component_BFSword x2`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GepItemStack {
    pub api_name: String,
    pub count: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GepItemOwner {
    pub summoner: String,
    pub tag_line: String,
    pub items: Vec<GepItemStack>,
}

/// Local player vitals from the `me` feature (`xp`, `health`, `rank`, `gold`, `summoner_name`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GepVitals {
    pub summoner_name: String,
    pub level: Option<u8>,
    pub xp_current: Option<u8>,
    pub xp_needed: Option<u8>,
    pub gold: Option<u8>,
    pub hp: Option<u8>,
    pub rank: Option<u8>,
}

/// One roster entry from `roster.player_status` (all 8 players, incl. health).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GepRosterPlayer {
    pub summoner: String,
    pub tag_line: String,
    pub index: Option<u8>,
    pub health: Option<u8>,
    /// GEP calls this field `xp`; observed values (5-8 mid-game) match player level, not XP points.
    pub level: Option<u8>,
    pub is_self: bool,
    pub rank: Option<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct GepSnapshot {
    /// Feature keys that have delivered at least one value (`store`, `board`, `bench`, ...).
    pub seen: BTreeSet<String>,
    /// `feature.key` pairs actually applied — guards against a feature delivering
    /// only unhandled keys (e.g. `store` without `shop_pieces`).
    pub seen_keys: BTreeSet<String>,
    /// `store.shop_pieces`: slot_1..5 -> unit (index = slot number - 1).
    pub shop: BTreeMap<u8, GepUnit>,
    /// `board.board_pieces`: own board cells -> unit.
    pub board: BTreeMap<u8, GepUnit>,
    /// `board.opponent_board_pieces`: spectated opponent cells -> unit.
    pub opponent_board: BTreeMap<u8, GepUnit>,
    /// `bench.bench_pieces`: bench cells -> unit.
    pub bench: BTreeMap<u8, GepUnit>,
    /// `carousel.carousel_pieces`: carousel slot -> unit.
    pub carousel: BTreeMap<u8, GepUnit>,
    /// `bench.item_bench`: item stacks for every player.
    pub item_owners: Vec<GepItemOwner>,
    /// `augments.me`: augment_1..3 -> api name (None when slot empty).
    pub augments: Vec<Option<String>>,
    /// `augments.picked_augment`: previously picked augment api names.
    pub picked_augments: Vec<String>,
    pub me: GepVitals,
    pub roster: Vec<GepRosterPlayer>,
    pub match_state: Option<bool>,
    pub battle_state: Option<bool>,
    pub round_type: Option<String>,
    pub opponents: Vec<String>,
    pub pseudo_match_id: Option<String>,
    pub game_mode: Option<String>,
    pub spectated_player: Option<String>,
    pub phase: Option<String>,
    pub received_at_ms: u64,
}

impl GepSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_fresh(&self, now_ms: u64, max_age_ms: u64) -> bool {
        self.received_at_ms > 0 && now_ms.saturating_sub(self.received_at_ms) <= max_age_ms
    }

    /// Apply one feature update. `feature` is the GEP feature name (`store`, `board`, ...),
    /// `key` the info-update key (`shop_pieces`, ...), `value` the raw JSON value
    /// (usually a string containing serialized JSON, sometimes a plain scalar).
    pub fn apply_feature_value(&mut self, feature: &str, key: &str, value: &Value) {
        self.seen.insert(feature.to_string());
        self.seen_keys.insert(format!("{feature}.{key}"));
        self.received_at_ms = now_epoch_ms();
        match (feature, key) {
            ("store", "shop_pieces") => self.shop = parse_unit_map(value),
            ("board", "board_pieces") => self.board = parse_unit_map(value),
            ("board", "opponent_board_pieces") => self.opponent_board = parse_unit_map(value),
            ("bench", "bench_pieces") => self.bench = parse_unit_map(value),
            ("carousel", "carousel_pieces") => self.carousel = parse_unit_map(value),
            ("bench", "item_bench") => self.item_owners = parse_item_owners(value),
            ("augments", "me") => self.augments = parse_augment_choices(value),
            ("augments", "picked_augment") => self.picked_augments = parse_picked_augments(value),
            ("me", "summoner_name") => {
                self.me.summoner_name = scalar_str(value).trim().to_string();
            }
            ("me", "xp") => {
                if let Some(obj) = json_object(value) {
                    self.me.level = json_u8(&obj, "level");
                    self.me.xp_current = json_u8(&obj, "current_xp");
                    self.me.xp_needed = json_u8(&obj, "xp_max");
                }
            }
            ("me", "health") => self.me.hp = scalar_u8(value, 0, 100),
            ("me", "rank") => self.me.rank = scalar_u8(value, 0, 8),
            ("me", "gold") => self.me.gold = scalar_u8(value, 0, 255),
            ("roster", "player_status") => {
                self.roster = parse_roster(value, &self.me.summoner_name)
            }
            ("match_info", "pseudo_match_id") => {
                let id = scalar_str(value).trim().to_string();
                if !id.is_empty() {
                    // Only reset when an established match id changes — the first id
                    // seen in a session must not wipe already-ingested unit state.
                    if self
                        .pseudo_match_id
                        .as_deref()
                        .is_some_and(|prev| prev != id)
                    {
                        self.reset_match_units();
                    }
                    self.pseudo_match_id = Some(id);
                }
            }
            ("match_info", "match_state") => self.match_state = scalar_bool(value),
            ("match_info", "battle_state") => self.battle_state = scalar_bool(value),
            ("match_info", "round_type") => {
                let s = scalar_str(value).trim().to_string();
                if !s.is_empty() {
                    self.round_type = Some(s);
                }
            }
            ("match_info", "opponent") => self.opponents = parse_string_list(value),
            ("match_info", "game_mode") => {
                let s = scalar_str(value).trim().to_string();
                if !s.is_empty() {
                    self.game_mode = Some(s);
                }
            }
            ("match_info", "board_spectate") => {
                let s = scalar_str(value).trim().to_string();
                self.spectated_player = (!s.is_empty()).then_some(s);
            }
            ("game_flow", "phase") => {
                let s = scalar_str(value).trim().to_string();
                if !s.is_empty() {
                    self.phase = Some(s);
                }
            }
            _ => {}
        }
    }

    /// Parse the plugin's POST body. Accepts `{ "snapshot": {feature: {key: value}} }`,
    /// a bare feature map, or a single raw GEP info-update `{feature, info}` object.
    pub fn apply_post_body(&mut self, body: &Value) {
        if let Some(snap) = body.get("snapshot").and_then(Value::as_object) {
            for (feature, keys) in snap {
                if let Some(keys) = keys.as_object() {
                    for (key, value) in keys {
                        self.apply_feature_value(feature, key, value);
                    }
                }
            }
            return;
        }
        if let (Some(feature), Some(info)) = (
            body.get("feature").and_then(Value::as_str),
            body.get("info").and_then(Value::as_object),
        ) {
            // InfoUpdates2Event shape: info = {<group>: {<key>: <value>}}.
            for group in info.values() {
                if let Some(keys) = group.as_object() {
                    for (key, value) in keys {
                        self.apply_feature_value(feature, key, value);
                    }
                }
            }
            return;
        }
        if let Some(features) = body.as_object() {
            for (feature, keys) in features {
                if let Some(keys) = keys.as_object() {
                    for (key, value) in keys {
                        self.apply_feature_value(feature, key, value);
                    }
                }
            }
        }
    }

    fn reset_match_units(&mut self) {
        self.shop.clear();
        self.board.clear();
        self.opponent_board.clear();
        self.bench.clear();
        self.carousel.clear();
        self.item_owners.clear();
        self.augments = vec![None, None, None];
        self.picked_augments.clear();
        self.me = GepVitals::default();
        self.match_state = None;
        self.battle_state = None;
        self.round_type = None;
        self.opponents.clear();
        self.spectated_player = None;
    }

    /// 5 shop slots resolved against the catalog. `None` when GEP never sent `store.shop_pieces`.
    pub fn shop_slots(&self, catalog: &TftCatalog) -> Option<Vec<ShopSlotState>> {
        if !self.seen_keys.contains("store.shop_pieces") {
            return None;
        }
        Some(
            (0..5)
                .map(|slot| {
                    let api = self
                        .shop
                        .get(&(slot as u8))
                        .map(|u| u.api_name.as_str())
                        .unwrap_or("");
                    let ch = catalog.find_champion_by_id(api);
                    ShopSlotState {
                        slot,
                        raw_text: api.to_string(),
                        matched_champion: ch.map(|c| c.name.clone()),
                        matched_api_name: ch.map(|c| c.id.clone()),
                        icon_url: ch.map(|c| c.icon_url.clone()).unwrap_or_default(),
                        cost: ch.map(|c| c.cost),
                        should_buy: false,
                        highlight_reason: None,
                    }
                })
                .collect(),
        )
    }

    /// Own board cells as fully-identified `OccupiedSlot`s (`board` feature seen).
    pub fn board_hexes(&self, catalog: &TftCatalog) -> Vec<OccupiedSlot> {
        self.board
            .iter()
            .map(|(i, u)| occupied_slot(*i, u, catalog))
            .collect()
    }

    /// Bench cells as fully-identified `OccupiedSlot`s (`bench` feature seen).
    pub fn bench_slots(&self, catalog: &TftCatalog) -> Vec<OccupiedSlot> {
        self.bench
            .iter()
            .map(|(i, u)| occupied_slot(*i, u, catalog))
            .collect()
    }

    /// 3 augment choice cards resolved against the catalog. `None` when no augment
    /// name is present (e.g. outside augment phases) so callers keep the OCR result.
    pub fn augment_slots(&self, catalog: &TftCatalog) -> Option<Vec<AugmentChoiceState>> {
        if self.augments.iter().all(Option::is_none) {
            return None;
        }
        Some(
            (0..3)
                .map(|slot| {
                    let api = self
                        .augments
                        .get(slot)
                        .cloned()
                        .flatten()
                        .unwrap_or_default();
                    let aug = catalog.find_augment_by_id(&api);
                    AugmentChoiceState {
                        slot,
                        raw_text: api.clone(),
                        matched_augment: aug.map(|a| a.name.clone()),
                        icon_url: aug.map(|a| a.icon_url.clone()).unwrap_or_default(),
                        tier: aug.and_then(|a| a.tier.clone()),
                        rarity: aug.map(|a| a.rarity.clone()).unwrap_or_default(),
                        description: aug.map(|a| a.description.clone()).unwrap_or_default(),
                        recommended: false,
                        reason: None,
                    }
                })
                .collect(),
        )
    }

    /// Roster as `LobbyPlayer`s — GEP reports health for every player, which the
    /// OCR sidebar cannot do reliably.
    pub fn lobby_players(&self) -> Vec<LobbyPlayer> {
        self.roster
            .iter()
            .map(|p| {
                let tag = p.tag_line.trim();
                let riot_id = if tag.is_empty() {
                    p.summoner.clone()
                } else {
                    format!("{}#{}", p.summoner, tag)
                };
                LobbyPlayer {
                    riot_id,
                    is_self: p.is_self
                        || (!self.me.summoner_name.is_empty()
                            && p.summoner.eq_ignore_ascii_case(&self.me.summoner_name)),
                    is_dead: p.health == Some(0),
                    hp: p.health,
                    level: p.level,
                    source: "gep".to_string(),
                }
            })
            .collect()
    }

    /// Item stacks sitting on the local player's item bench.
    pub fn self_item_owner(&self) -> Option<&GepItemOwner> {
        self.item_owners.iter().find(|o| {
            !self.me.summoner_name.is_empty()
                && o.summoner.eq_ignore_ascii_case(&self.me.summoner_name)
        })
    }

    /// Items held by board/bench units plus the item bench, resolved to `ObservedItem`s.
    /// GEP item ids are exact `DA_*` catalog ids — no fuzzy matching needed.
    pub fn observed_items(&self, catalog: &TftCatalog) -> Vec<ObservedItem> {
        let mut map: BTreeMap<String, ObservedItem> = BTreeMap::new();
        let mut push = |api: &str, count: u8| {
            if api.is_empty() {
                return;
            }
            let item = catalog.find_item_by_id(api);
            let entry = map
                .entry(api.to_ascii_lowercase())
                .or_insert_with(|| ObservedItem {
                    id: api.to_string(),
                    name: item
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| api.to_string()),
                    icon_url: item.map(|i| i.icon_url.clone()).unwrap_or_default(),
                    is_component: api.starts_with("DA_Component_")
                        || item.is_some_and(|i| i.is_component),
                    count: 0,
                    slots: Vec::new(),
                });
            entry.count = entry.count.saturating_add(count.max(1));
        };
        for unit in self
            .board
            .values()
            .chain(self.bench.values())
            .chain(self.carousel.values())
        {
            for api in &unit.items {
                push(api, 1);
            }
        }
        if let Some(owner) = self.self_item_owner() {
            for stack in &owner.items {
                push(&stack.api_name, stack.count);
            }
        }
        map.into_values().collect()
    }

    /// Merge GEP-derived items into an existing OCR-derived list: GEP wins per id,
    /// ids only seen by OCR are kept.
    pub fn merge_observed_items(&self, catalog: &TftCatalog, existing: &mut Vec<ObservedItem>) {
        for item in self.observed_items(catalog) {
            if let Some(slot) = existing
                .iter_mut()
                .find(|e| e.id.eq_ignore_ascii_case(&item.id))
            {
                *slot = item;
            } else {
                existing.push(item);
            }
        }
    }

    /// Number of distinct item-bench stacks for the local player (approximates occupied slots).
    pub fn self_item_bench_count(&self) -> usize {
        self.self_item_owner().map(|o| o.items.len()).unwrap_or(0)
    }
}

fn occupied_slot(index: u8, unit: &GepUnit, catalog: &TftCatalog) -> OccupiedSlot {
    OccupiedSlot {
        index,
        stars: unit.level.clamp(1, 3),
        unit: unit_identity(unit, catalog),
        visual_hash: None,
    }
}

fn unit_identity(unit: &GepUnit, catalog: &TftCatalog) -> Option<SlotIdentity> {
    if unit.api_name.is_empty() {
        return None;
    }
    let ch = catalog.find_champion_by_id(&unit.api_name);
    Some(SlotIdentity {
        api_name: unit.api_name.clone(),
        name: ch
            .map(|c| c.name.clone())
            .unwrap_or_else(|| unit.api_name.clone()),
        icon_url: ch.map(|c| c.icon_url.clone()).unwrap_or_default(),
        cost: ch.map(|c| c.cost).unwrap_or(0),
        source: HexIdentitySource::GameEvents,
        confidence: 1.0,
    })
}

/// Unwrap a value that may be a JSON string containing serialized JSON.
fn json_object(value: &Value) -> Option<serde_json::Map<String, Value>> {
    match value {
        Value::Object(map) => Some(map.clone()),
        Value::String(s) => serde_json::from_str::<Value>(s)
            .ok()
            .and_then(|v| v.as_object().cloned()),
        _ => None,
    }
}

fn scalar_str(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn scalar_u8(value: &Value, min: u8, max: u8) -> Option<u8> {
    let n = match value {
        Value::Number(n) => n.as_u64()?,
        Value::String(s) => s.trim().parse::<u64>().ok()?,
        _ => return None,
    };
    u8::try_from(n).ok().filter(|v| (min..=max).contains(v))
}

fn scalar_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn json_u8(obj: &serde_json::Map<String, Value>, key: &str) -> Option<u8> {
    obj.get(key).and_then(|v| scalar_u8(v, 0, u8::MAX))
}

/// Parse `{ "cell_1": {...}, "cell_2": {...} }` (or `slot_N`) into index -> unit.
/// Cell numbers are 1-based per the GEP docs; index = n - 1.
fn parse_unit_map(value: &Value) -> BTreeMap<u8, GepUnit> {
    let mut out = BTreeMap::new();
    let Some(obj) = json_object(value) else {
        return out;
    };
    for (key, unit_value) in obj {
        let Some(num) = key
            .rsplit(|c: char| !c.is_ascii_digit())
            .next()
            .filter(|s| !s.is_empty())
            .and_then(|s| s.parse::<u8>().ok())
        else {
            continue;
        };
        let unit = GepUnit::parse(&unit_value);
        if unit.is_empty() {
            continue;
        }
        // shortcut: cell numbering base/order is inferred from docs (1-based, row-major);
        // verify against a live feed before trusting board positions. Upgrade path:
        // confirm ordering with real GEP dumps and adjust the offset here.
        let index = num.saturating_sub(1);
        out.insert(index, unit);
    }
    out
}

fn parse_item_owners(value: &Value) -> Vec<GepItemOwner> {
    let Some(arr) = (match value {
        Value::String(s) => serde_json::from_str::<Value>(s).ok(),
        other => Some(other.clone()),
    })
    .and_then(|v| v.as_array().cloned()) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|entry| {
            let obj = entry.as_object()?;
            let items = obj
                .get("bench_items")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|it| {
                            let o = it.as_object()?;
                            let api = o.get("name").and_then(Value::as_str)?.trim();
                            if api.is_empty() {
                                return None;
                            }
                            let count = o
                                .get("count")
                                .and_then(|v| match v {
                                    Value::Number(n) => n.as_u64(),
                                    Value::String(s) => s.trim().parse().ok(),
                                    _ => None,
                                })
                                .unwrap_or(1)
                                .clamp(1, 99) as u8;
                            Some(GepItemStack {
                                api_name: api.to_string(),
                                count,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(GepItemOwner {
                summoner: obj
                    .get("summoner")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                tag_line: obj
                    .get("tag_line")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                items,
            })
        })
        .collect()
}

fn parse_augment_choices(value: &Value) -> Vec<Option<String>> {
    let mut out = vec![None, None, None];
    let Some(obj) = json_object(value) else {
        return out;
    };
    for slot in 1..=3usize {
        if let Some(name) = obj
            .get(&format!("augment_{slot}"))
            .and_then(|v| v.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            out[slot - 1] = Some(name.to_string());
        }
    }
    out
}

fn parse_picked_augments(value: &Value) -> Vec<String> {
    let Some(obj) = json_object(value) else {
        return Vec::new();
    };
    obj.values()
        .filter_map(|v| v.get("name").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn parse_roster(value: &Value, self_name: &str) -> Vec<GepRosterPlayer> {
    let Some(obj) = json_object(value) else {
        return Vec::new();
    };
    obj.iter()
        .filter_map(|(summoner, entry)| {
            let o = entry.as_object()?;
            let tag_line = o
                .get("tag_line")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let health = o.get("health").and_then(|v| scalar_u8(v, 0, 100));
            // GEP roster "xp" holds the player level (observed 5-8 mid-game), not XP points.
            let level = o
                .get("xp")
                .and_then(|v| scalar_u8(v, 1, 10))
                .or_else(|| o.get("level").and_then(|v| scalar_u8(v, 1, 10)));
            Some(GepRosterPlayer {
                summoner: summoner.trim().to_string(),
                tag_line,
                index: o.get("index").and_then(|v| scalar_u8(v, 0, 7)),
                health,
                level,
                is_self: o
                    .get("localplayer")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    || (!self_name.is_empty() && summoner.eq_ignore_ascii_case(self_name)),
                rank: o.get("rank").and_then(|v| scalar_u8(v, 0, 8)),
            })
        })
        .collect()
}

fn parse_string_list(value: &Value) -> Vec<String> {
    match value {
        Value::String(s) => {
            if let Ok(parsed) = serde_json::from_str::<Value>(s) {
                return parse_string_list(&parsed);
            }
            s.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        }
        Value::Array(arr) => arr
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s.trim().to_string()),
                Value::Object(o) => o
                    .get("name")
                    .or_else(|| o.get("summoner"))
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_string()),
                _ => None,
            })
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn catalog() -> TftCatalog {
        TftCatalog::load_bundled().expect("bundled catalog")
    }

    #[test]
    fn parses_doc_example_payloads() {
        let mut snap = GepSnapshot::new();
        // store.shop_pieces (value is a JSON-encoded string, as GEP sends it)
        snap.apply_feature_value(
            "store",
            "shop_pieces",
            &json!("{\"slot_1\":{\"name\":\"DA_Varus19\",\"traits\":[\"DA_DemonVision19\"]},\"slot_2\":{\"name\":\"DA_Sold\"}}"),
        );
        assert_eq!(snap.shop.len(), 1);
        assert_eq!(snap.shop[&0].api_name, "DA_Varus19");

        snap.apply_feature_value(
            "board",
            "board_pieces",
            &json!("{\"cell_1\":{\"name\":\"DA_Varus19\",\"level\":\"3\",\"item_1\":\"DA_RedBuff\",\"item_2\":\"\",\"item_3\":\"\"}}"),
        );
        assert_eq!(snap.board[&0].level, 3);
        assert_eq!(snap.board[&0].items[0], "DA_RedBuff");

        snap.apply_feature_value(
            "me",
            "xp",
            &json!("{\"level\":7,\"current_xp\":17,\"xp_max\":60}"),
        );
        assert_eq!(snap.me.level, Some(7));
        assert_eq!(snap.me.xp_current, Some(17));

        snap.apply_feature_value("me", "health", &json!("78"));
        assert_eq!(snap.me.hp, Some(78));
        snap.apply_feature_value("me", "gold", &json!("46"));
        assert_eq!(snap.me.gold, Some(46));

        snap.apply_feature_value(
            "roster",
            "player_status",
            &json!("{\"FlezzVN\":{\"index\":4,\"health\":69,\"xp\":6,\"localplayer\":false,\"rank\":0,\"tag_line\":\"PBE\"},\"JacksAtPBE\":{\"index\":3,\"health\":0,\"xp\":5,\"localplayer\":true,\"rank\":8,\"tag_line\":\"1155\"}}"),
        );
        assert_eq!(snap.roster.len(), 2);
        assert_eq!(snap.roster[1].health, Some(0));
        assert!(snap.roster[1].is_self);

        snap.apply_feature_value(
            "augments",
            "me",
            &json!("{\"augment_1\":{\"name\":\"DA_19_AimHigh\"},\"augment_2\":{\"name\":\"\"},\"augment_3\":{\"name\":\"DA_19_ArcanistCirclet\"}}"),
        );
        assert_eq!(snap.augments[0].as_deref(), Some("DA_19_AimHigh"));
        assert!(snap.augments[1].is_none());

        snap.apply_feature_value("match_info", "match_state", &json!("true"));
        assert_eq!(snap.match_state, Some(true));
        snap.apply_feature_value("game_flow", "phase", &json!("Ingame"));
        assert_eq!(snap.phase.as_deref(), Some("Ingame"));
    }

    #[test]
    fn catalog_resolved_slots_and_lobby() {
        let cat = catalog();
        let mut snap = GepSnapshot::new();
        snap.apply_feature_value(
            "store",
            "shop_pieces",
            &json!("{\"slot_1\":{\"name\":\"DA_Varus19\"},\"slot_5\":{\"name\":\"DA_Leona19\"}}"),
        );
        let shop = snap.shop_slots(&cat).expect("store seen");
        assert_eq!(shop.len(), 5);
        assert_eq!(shop[0].matched_champion.as_deref(), Some("Varus"));
        assert_eq!(shop[0].matched_api_name.as_deref(), Some("DA_Varus19"));
        assert_eq!(shop[4].matched_champion.as_deref(), Some("Leona"));
        assert!(shop[1].matched_champion.is_none());

        snap.apply_feature_value(
            "board",
            "board_pieces",
            &json!("{\"cell_2\":{\"name\":\"DA_Annie19\",\"level\":\"2\",\"item_1\":\"DA_Component_BFSword\"}}"),
        );
        snap.apply_feature_value(
            "bench",
            "bench_pieces",
            &json!("{\"cell_1\":{\"name\":\"DA_Bard19\",\"level\":\"1\"}}"),
        );
        let hexes = snap.board_hexes(&cat);
        let bench = snap.bench_slots(&cat);
        assert_eq!(hexes.len(), 1);
        assert_eq!(hexes[0].index, 1);
        assert_eq!(hexes[0].stars, 2);
        assert_eq!(
            hexes[0].unit.as_ref().map(|u| u.name.as_str()),
            Some("Annie")
        );
        assert_eq!(
            hexes[0].unit.as_ref().map(|u| u.source),
            Some(HexIdentitySource::GameEvents)
        );
        assert_eq!(bench.len(), 1);
        assert_eq!(bench[0].index, 0);

        let items = snap.observed_items(&cat);
        assert!(items.iter().any(|i| i.id == "DA_Component_BFSword"));

        snap.apply_feature_value(
            "augments",
            "me",
            &json!("{\"augment_1\":{\"name\":\"DA_19_AimHigh\"}}"),
        );
        let aug = snap.augment_slots(&cat).expect("augment present");
        assert_eq!(
            aug[0].matched_augment.as_deref(),
            Some("Hướng Tới Đỉnh Cao")
        );
    }

    #[test]
    fn post_body_snapshot_and_single_update_forms() {
        let mut snap = GepSnapshot::new();
        snap.apply_post_body(&json!({
            "snapshot": {
                "store": {"shop_pieces": "{\"slot_1\":{\"name\":\"DA_Ekko19\"}}"},
                "me": {"gold": "30", "health": "92"}
            }
        }));
        assert_eq!(snap.me.gold, Some(30));
        assert_eq!(snap.me.hp, Some(92));
        assert_eq!(snap.shop[&0].api_name, "DA_Ekko19");

        // Raw InfoUpdates2Event shape: {feature, info: {<group>: {<key>: value}}}
        let mut snap2 = GepSnapshot::new();
        snap2.apply_post_body(&json!({
            "feature": "board",
            "info": {"board": {"board_pieces": "{\"cell_1\":{\"name\":\"DA_Gnar19\",\"level\":\"1\"}}"}}
        }));
        assert_eq!(snap2.board[&0].api_name, "DA_Gnar19");
    }

    #[test]
    fn new_match_id_resets_unit_state() {
        let mut snap = GepSnapshot::new();
        snap.apply_feature_value(
            "store",
            "shop_pieces",
            &json!("{\"slot_1\":{\"name\":\"DA_Ekko19\"}}"),
        );
        snap.apply_feature_value("match_info", "pseudo_match_id", &json!("abc"));
        assert_eq!(snap.shop.len(), 1);
        snap.apply_feature_value("match_info", "pseudo_match_id", &json!("def"));
        assert!(snap.shop.is_empty());
        assert_eq!(snap.pseudo_match_id.as_deref(), Some("def"));
    }
}
