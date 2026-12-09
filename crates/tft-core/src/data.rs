use crate::types::{
    AugmentInfo, ChampionInfo, CompTip, CompUnit, CompUnitItem, ItemInfo, MetaComp, TftDataset,
    TraitInfo,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

static BUNDLED_DATASET_JSON: &str = include_str!("../data/tft_vi_set19.json");
const DATASET_SCHEMA_VERSION: u8 = 3;

fn validate_ids<'a>(kind: &str, ids: impl IntoIterator<Item = &'a str>) -> anyhow::Result<()> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        anyhow::ensure!(!id.trim().is_empty() && seen.insert(id.to_lowercase()), "Empty or duplicate {kind} ID: {id}");
    }
    Ok(())
}

impl TftDataset {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.schema_version == DATASET_SCHEMA_VERSION, "Phiên bản dữ liệu lưu không tương thích");
        anyhow::ensure!(!self.patch.trim().is_empty() && self.set_number > 0 && self.locale == "vi_VN", "Invalid dataset patch, set or locale");
        anyhow::ensure!(!self.champions.is_empty() && !self.items.is_empty() && !self.traits.is_empty()
            && !self.augments.is_empty() && !self.comps.is_empty(), "Dataset is incomplete");
        validate_ids("champion", self.champions.iter().map(|c| c.id.as_str()))?;
        validate_ids("item", self.items.iter().map(|c| c.id.as_str()))?;
        validate_ids("trait", self.traits.iter().map(|c| c.id.as_str()))?;
        validate_ids("augment", self.augments.iter().map(|c| c.id.as_str()))?;
        validate_ids("comp", self.comps.iter().map(|c| c.slug.as_str()))?;

        let mut codes = std::collections::HashSet::new();
        let mut orders = std::collections::HashSet::new();
        let mut planner = HashMap::new();
        for c in &self.champions {
            anyhow::ensure!(!c.name.trim().is_empty() && c.cost > 0, "Invalid champion: {}", c.id);
            anyhow::ensure!(c.icon_url.starts_with("https://"), "Missing champion icon URL: {}", c.id);
            anyhow::ensure!(c.team_code.len() == 3 && c.team_code != "000" && c.team_code.bytes().all(|b| b.is_ascii_hexdigit())
                && codes.insert(c.team_code.to_lowercase()), "Invalid or duplicate champion team code: {}", c.id);
            let order = c.planner_order.ok_or_else(|| anyhow::anyhow!("Missing planner order: {}", c.id))?;
            anyhow::ensure!(orders.insert(order), "Duplicate planner order: {order}");
            planner.insert(c.id.to_lowercase(), (order, c.team_code.clone()));
        }
        let components: std::collections::HashSet<_> = self.items.iter().filter(|i| i.is_component).map(|i| i.id.as_str()).collect();
        let mut recipe_pairs = std::collections::HashSet::new();
        for item in &self.items {
            anyhow::ensure!(!item.name.trim().is_empty() && item.recipe.len() == item.recipe_names.len(), "Invalid item: {}", item.id);
            anyhow::ensure!(item.icon_url.starts_with("https://"), "Missing item icon URL: {}", item.id);
            anyhow::ensure!(if item.is_component { item.recipe.is_empty() } else { item.recipe.len() == 2 }, "Invalid item recipe: {}", item.id);
            anyhow::ensure!(item.recipe.iter().all(|id| components.contains(id.as_str())), "Unknown recipe component: {}", item.id);
            if let [first, second] = item.recipe.as_slice() {
                let mut pair = [first.as_str(), second.as_str()];
                pair.sort_unstable();
                anyhow::ensure!(recipe_pairs.insert(pair), "Duplicate recipe: {}", item.id);
            }
        }
        anyhow::ensure!(self.set_number != 19 || (components.len() == 10 && recipe_pairs.len() == 55),
            "Incomplete Set 19 item recipes");
        for t in &self.traits {
            anyhow::ensure!(!t.name.trim().is_empty() && t.breakpoints.iter().all(|n| *n > 0)
                && t.breakpoints.windows(2).all(|p| p[0] < p[1]), "Invalid trait: {}", t.id);
            anyhow::ensure!(t.icon_url.starts_with("https://"), "Missing trait icon URL: {}", t.id);
        }
        anyhow::ensure!(self.augments.iter().all(|a| !a.name.trim().is_empty()
            && (a.icon_url.is_empty() || a.icon_url.starts_with("https://"))), "Augment metadata is invalid");
        for c in &self.comps {
            anyhow::ensure!(!c.title.trim().is_empty() && !c.core_units.is_empty() && c.core_units.len() <= 28, "Invalid comp: {}", c.slug);
            for u in c.core_units.iter().chain(&c.early_units) {
                anyhow::ensure!(!u.api_name.trim().is_empty() && !u.name.trim().is_empty() && (1..=3).contains(&u.stars)
                    && u.board_index.is_none_or(|n| (0..28).contains(&n)), "Invalid unit in comp {}", c.slug);
            }
            let units: Vec<_> = c.core_units.iter().map(|u| u.api_name.as_str()).collect();
            anyhow::ensure!(c.team_planner_code == encode_team_planner_code(&units, &planner, self.set_number), "Invalid or partial team code: {}", c.slug);
            if let Some(s) = &c.stats {
                anyhow::ensure!(s.avg_place.is_finite() && (1.0..=8.0).contains(&s.avg_place)
                    && s.top4_rate.is_finite() && (0.0..=100.0).contains(&s.top4_rate)
                    && s.win_rate.is_finite() && (0.0..=100.0).contains(&s.win_rate), "Invalid statistics: {}", c.slug);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ChampionMatch {
    pub champion: ChampionInfo,
    pub score: f32,
}

#[derive(Debug, Clone)]
pub struct AugmentMatch {
    pub augment: AugmentInfo,
    pub score: f32,
}

#[derive(Debug, Clone)]
pub struct TftCatalog {
    pub dataset: TftDataset,
    champion_index: Vec<(String, usize)>,
    augment_index: Vec<(String, usize)>,
}

impl TftCatalog {
    pub fn load_bundled() -> anyhow::Result<Self> {
        let dataset: TftDataset = serde_json::from_str(BUNDLED_DATASET_JSON)?;
        dataset.validate()?;
        Ok(Self::from_dataset(dataset))
    }

    pub fn load_with_override(cache_path: Option<&Path>) -> anyhow::Result<Self> {
        let bundled = Self::load_bundled()?;
        if let Some(path) = cache_path {
            if path.exists() {
                if let Ok(raw) = std::fs::read_to_string(path) {
                    if let Ok(dataset) = serde_json::from_str::<TftDataset>(&raw) {
                        if dataset.set_number == bundled.dataset.set_number && dataset.validate().is_ok() {
                            return Ok(Self::from_dataset(dataset));
                        }
                    }
                }
            }
        }
        Ok(bundled)
    }

    pub fn from_dataset(mut dataset: TftDataset) -> Self {
        // Existing comp stats have no source patch or exact-board provenance.
        for comp in &mut dataset.comps {
            comp.stats = None;
        }
        for augment in &mut dataset.augments {
            augment.description = plain_tooltip(&augment.description);
        }
        let champion_index = dataset
            .champions
            .iter()
            .enumerate()
            .map(|(i, c)| (normalize_vi_text(&c.name), i))
            .collect();
        let augment_index = dataset
            .augments
            .iter()
            .enumerate()
            .map(|(i, a)| (normalize_vi_text(&a.name), i))
            .collect();
        Self {
            dataset,
            champion_index,
            augment_index,
        }
    }

    /// Fuzzy match an OCR shop nameplate against Vietnamese/English champion names.
    pub fn match_champion(&self, raw_ocr: &str) -> Option<ChampionMatch> {
        let cleaned = clean_shop_champion_text(raw_ocr);
        let idx = best_fuzzy_match(cleaned, &self.champion_index, 0.62)?;
        Some(ChampionMatch {
            champion: self.dataset.champions[idx.0].clone(),
            score: idx.1,
        })
    }

    /// Fuzzy match an OCR augment title against Vietnamese Set 19 augments.
    pub fn match_augment(&self, raw_ocr: &str) -> Option<AugmentMatch> {
        let idx = best_fuzzy_match(raw_ocr, &self.augment_index, 0.65)?;
        Some(AugmentMatch {
            augment: self.dataset.augments[idx.0].clone(),
            score: idx.1,
        })
    }

    pub fn search_comps(&self, query: &str) -> Vec<&MetaComp> {
        let q = normalize_vi_text(query);
        if q.is_empty() {
            return self.dataset.comps.iter().collect();
        }
        let champ_traits: HashMap<&str, &[String]> = self
            .dataset
            .champions
            .iter()
            .map(|c| (c.id.as_str(), c.traits.as_slice()))
            .collect();
        self.dataset
            .comps
            .iter()
            .filter(|c| {
                normalize_vi_text(&c.title).contains(&q)
                    || c.core_units.iter().any(|u| {
                        normalize_vi_text(&u.name).contains(&q)
                            || champ_traits
                                .get(u.api_name.as_str())
                                .is_some_and(|ts| ts.iter().any(|t| normalize_vi_text(t).contains(&q)))
                    })
            })
            .collect()
    }

    pub fn search_items(&self, query: &str) -> Vec<&ItemInfo> {
        let q = normalize_vi_text(query);
        self.dataset
            .items
            .iter()
            .filter(|i| {
                !i.is_component
                    && (q.is_empty()
                        || normalize_vi_text(&i.name).contains(&q)
                        || i.recipe_names
                            .iter()
                            .any(|r| normalize_vi_text(r).contains(&q)))
            })
            .collect()
    }

    pub fn find_comp(&self, slug: &str) -> Option<&MetaComp> {
        self.dataset.comps.iter().find(|c| c.slug == slug)
    }

    pub fn custom_team_code(&self, set_number: u8, units: &[String]) -> anyhow::Result<String> {
        anyhow::ensure!(set_number == self.dataset.set_number, "Bàn cờ thuộc set khác");
        anyhow::ensure!((1..=28).contains(&units.len()), "Bàn cờ cần từ 1 đến 28 ô có tướng");
        let lookup: HashMap<_, _> = self.dataset.champions.iter().filter_map(|champion| {
            Some((champion.id.to_ascii_lowercase(), (champion.planner_order?, champion.team_code.clone())))
        }).collect();
        anyhow::ensure!(units.iter().all(|id| lookup.contains_key(&id.to_ascii_lowercase())), "Có tướng thiếu mã Team Planner trong danh mục hiện tại");
        let unit_ids: Vec<_> = units.iter().map(String::as_str).collect();
        let code = encode_team_planner_code(&unit_ids, &lookup, set_number);
        anyhow::ensure!(!code.is_empty(), "Team Planner hỗ trợ tối đa 10 tướng khác nhau");
        Ok(code)
    }
}

/// Strip leading/trailing frame borders and a trailing whitespace-separated gold cost badge
/// (e.g. `"| Zed 4"` -> `"Zed"`, `"| Vi 1"` -> `"Vi"`) while preserving embedded digits (`"Ahr1"`).
fn clean_shop_champion_text(raw: &str) -> &str {
    const TRIM_NOISE: &[char] = &[' ', '\t', '\r', '\n', '|', '[', ']', '(', ')', '{', '}', '•', '·', '—', '-', ':', ';'];
    let trimmed = raw.trim_matches(TRIM_NOISE);
    if let Some((prefix, tail)) = trimmed.rsplit_once(char::is_whitespace) {
        let clean_tail = tail.trim_matches(TRIM_NOISE);
        let clean_prefix = prefix.trim_end_matches(TRIM_NOISE);
        let cost_part = clean_tail
            .strip_suffix(['g', 'G', 'v', 'V'])
            .unwrap_or(clean_tail);
        if matches!(cost_part, "1" | "2" | "3" | "4" | "5")
            && clean_prefix.chars().any(char::is_alphabetic)
        {
            return clean_prefix;
        }
    }
    trimmed
}

fn best_fuzzy_match(
    raw_ocr: &str,
    index: &[(String, usize)],
    min_score: f32,
) -> Option<(usize, f32)> {
    let query = normalize_vi_text(raw_ocr);
    if query.chars().count() < 2 || query.chars().count() > 256 {
        return None;
    }

    let mut best: Option<(usize, f32)> = None;
    let mut ambiguous = false;
    for (norm_name, idx) in index {
        let score = if norm_name == &query { 1.0 } else { ocr_similarity_score(&query, norm_name) };
        if score >= min_score && best.is_none_or(|(_, b)| score > b + 1e-6) {
            best = Some((*idx, score));
            ambiguous = false;
        } else if best.is_some_and(|(_, b)| (score - b).abs() <= 1e-6) {
            ambiguous = true;
        }
    }
    best.filter(|_| !ambiguous)
}

/// Strip Vietnamese diacritics, punctuation, and whitespace for OCR-tolerant matching.
pub fn normalize_vi_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.nfd() {
        let mapped = match ch {
            'đ' | 'Đ' => Some('d'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            c if c.is_alphabetic() => Some(c.to_lowercase().next().unwrap_or(c)),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
        }
    }
    out
}

/// OCR-aware normalized similarity score in `[0.0, 1.0]` over already-normalized strings.
pub fn ocr_similarity_score(a: &str, b: &str) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    if b.contains(a) || a.contains(b) {
        let min_len = a.chars().count().min(b.chars().count()) as f32;
        let max_len = a.chars().count().max(b.chars().count()) as f32;
        if min_len >= 3.0 {
            return min_len / max_len;
        }
    }
    let dist_scaled = ocr_edit_distance(a, b) as f32;
    let max_len = a.chars().count().max(b.chars().count()) as f32 * 10.0;
    (1.0 - dist_scaled / max_len).max(0.0)
}

fn ocr_sub_cost(a: char, b: char) -> usize {
    if a == b {
        return 0;
    }
    let is_confusable = matches!(
        (a, b),
        ('1', 'i')
            | ('i', '1')
            | ('1', 'l')
            | ('l', '1')
            | ('i', 'l')
            | ('l', 'i')
            | ('0', 'o')
            | ('o', '0')
            | ('5', 's')
            | ('s', '5')
    );
    if is_confusable { 2 } else { 10 }
}

fn ocr_edit_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_chars.len()).map(|j| j * 10).collect();
    let mut curr = vec![0; b_chars.len() + 1];
    for (i, &ca) in a_chars.iter().enumerate() {
        curr[0] = (i + 1) * 10;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = ocr_sub_cost(ca, cb);
            curr[j + 1] = (prev[j + 1] + 10).min(curr[j] + 10).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}

fn tier_rank(tier: &str) -> u8 {
    match tier {
        "S" => 4,
        "A" => 3,
        "B" => 2,
        "C" => 1,
        _ => 0,
    }
}

fn plain_tooltip(input: &str) -> String {
    let mut text = String::new();
    let mut rest = input;
    while let Some((before, after)) = rest.split_once('<') {
        text.push_str(before);
        let Some((tag, tail)) = after.split_once('>') else {
            rest = &rest[before.len()..];
            break;
        };
        if tag.contains('<') {
            text.push('<');
            rest = after;
            continue;
        }
        let tag = tag.trim().to_ascii_lowercase();
        if tag == "br" || tag == "br/" || tag == "br /" {
            text.push('\n');
        } else if !matches!(tag.as_bytes().first(), Some(b'a'..=b'z' | b'/')) {
            text.push('<');
            text.push_str(&after[..after.len() - tail.len()]);
        }
        rest = tail;
    }
    text.push_str(rest);
    text.trim().to_owned()
}

/// Sync latest Vietnamese data from Riot DataDragon (`vi_VN`) + TFTAcademy (comps + augments),
/// preserving craftable item component recipes from the existing dataset.
pub fn sync_latest_dataset(existing: &TftDataset) -> anyhow::Result<TftDataset> {
    existing.validate()?;
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("TFT-Overlay-VN/0.1")
        .build()?;

    let versions: Vec<String> = client
        .get("https://ddragon.leagueoflegends.com/api/versions.json")
        .send()?
        .error_for_status()?
        .json()?;
    let cdn_version = versions
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("Empty DataDragon versions list"))?;

    let dd_base = format!("https://ddragon.leagueoflegends.com/cdn/{cdn_version}/data/vi_VN");
    let champs_v: Value = client.get(format!("{dd_base}/tft-champion.json")).send()?.error_for_status()?.json()?;
    let items_v: Value = client.get(format!("{dd_base}/tft-item.json")).send()?.error_for_status()?.json()?;
    let traits_v: Value = client.get(format!("{dd_base}/tft-trait.json")).send()?.error_for_status()?.json()?;
    let augs_v: Value = client.get(format!("{dd_base}/tft-augments.json")).send()?.error_for_status()?.json()?;

    let ta_comps_v: Value = client
        .get(format!("https://tftacademy.com/api/tierlist/comps?set={}", existing.set_number))
        .send()?
        .error_for_status()?
        .json()?;
    let ta_augs_v: Value = client
        .get(format!("https://tftacademy.com/api/tierlist/augments?set={}", existing.set_number))
        .send()?
        .error_for_status()?
        .json()?;

    parse_synced_dataset(existing, SyncSources {
        champions: champs_v, items: items_v, traits: traits_v, augments: augs_v,
        comps: ta_comps_v, augment_tiers: ta_augs_v,
    })
}

#[derive(serde::Deserialize)]
struct SyncSources {
    champions: Value, items: Value, traits: Value, augments: Value,
    comps: Value, augment_tiers: Value,
}

fn ddragon_icon_url(
    patch: &str,
    group: &str,
    entry: &Value,
    id: &str,
    previous: Option<&str>,
) -> String {
    let image = entry.get("image");
    let filename = image
        .and_then(|img| {
            if group == "tft-champion" {
                img.get("icon").or_else(|| img.get("full"))
            } else {
                img.get("full").or_else(|| img.get("icon"))
            }
        })
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(file) = filename {
        return format!("https://ddragon.leagueoflegends.com/cdn/{patch}/img/{group}/{file}");
    }
    if let Some(prev) = previous.filter(|s| s.starts_with("https://")) {
        if let Some((_, rest)) = prev.split_once("/img/") {
            return format!("https://ddragon.leagueoflegends.com/cdn/{patch}/img/{rest}");
        }
        return prev.to_string();
    }
    format!("https://ddragon.leagueoflegends.com/cdn/{patch}/img/{group}/{id}.png")
}

fn parse_synced_dataset(existing: &TftDataset, sources: SyncSources) -> anyhow::Result<TftDataset> {
    let SyncSources { champions: champs_v, items: items_v, traits: traits_v,
        augments: augs_v, comps: ta_comps_v, augment_tiers: ta_augs_v } = sources;
    let versions = [&champs_v, &items_v, &traits_v, &augs_v].map(|source| {
        source.get("version").and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty())
    });
    let patch = versions[0].filter(|version| versions.iter().all(|v| *v == Some(*version)))
        .ok_or_else(|| anyhow::anyhow!("Nguồn Data Dragon thiếu phiên bản hoặc chứa dữ liệu từ nhiều bản khác nhau"))?
        .to_owned();
    anyhow::ensure!(ta_augs_v.get("augments_tierlists").and_then(Value::as_array).is_some_and(|a| !a.is_empty()), "Augment tier metadata is incomplete");
    let mut existing_recipes: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::new();
    let mut existing_item_icons: HashMap<String, String> = HashMap::new();
    for item in &existing.items {
        existing_item_icons.insert(item.id.clone(), item.icon_url.clone());
        if item.recipe.len() == 2 {
            existing_recipes.insert(item.id.clone(), (item.recipe.clone(), item.recipe_names.clone()));
        }
    }

    let mut existing_champs: HashMap<String, (Vec<String>, String, String, Option<usize>, String)> = HashMap::new();
    for c in &existing.champions {
        existing_champs.insert(
            c.id.to_lowercase(),
            (c.traits.clone(), c.team_code.clone(), c.unlock_hint.clone(), c.planner_order, c.icon_url.clone()),
        );
    }

    let mut existing_trait_bps: HashMap<String, (Vec<u8>, String)> = HashMap::new();
    for t in &existing.traits {
        existing_trait_bps.insert(t.id.clone(), (t.breakpoints.clone(), t.icon_url.clone()));
    }

    let mut champions = Vec::new();
    let mut champ_map: HashMap<String, (String, u8)> = HashMap::new();
    let mut planner_lookup: HashMap<String, (usize, String)> = HashMap::new();
    if let Some(obj) = champs_v.get("data").and_then(|v| v.as_object()) {
        for (id, val) in obj {
            if !existing_champs.contains_key(&id.to_lowercase()) { continue; }
            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or(id).trim().to_string();
            let cost = val
                .get("cost")
                .or_else(|| val.get("tier"))
                .and_then(|v| v.as_u64())
                .and_then(|v| u8::try_from(v).ok())
                .filter(|v| *v > 0)
                .ok_or_else(|| anyhow::anyhow!("Invalid champion cost for {id}"))?;
            let (traits, team_code, unlock_hint, order, prev_icon) = existing_champs
                .get(&id.to_lowercase())
                .cloned()
                .unwrap_or_default();
            if let Some(order) = order {
                planner_lookup.insert(id.to_lowercase(), (order, team_code.clone()));
            }
            champ_map.insert(id.to_lowercase(), (name.clone(), cost));
            let icon_url = ddragon_icon_url(&patch, "tft-champion", val, id, Some(&prev_icon));
            champions.push(ChampionInfo {
                id: id.clone(),
                name,
                cost,
                icon_url,
                traits,
                team_code,
                planner_order: order,
                unlock_hint,
            });
        }
    }
    anyhow::ensure!(champions.len() == existing.champions.len(), "Champion roster changed or is incomplete; regenerate the bundled dataset");
    for unit in existing.comps.iter().flat_map(|c| c.core_units.iter().chain(&c.early_units)) {
        champ_map.entry(unit.api_name.to_lowercase()).or_insert_with(|| (unit.name.clone(), unit.cost));
    }
    champions.sort_by(|a, b| a.cost.cmp(&b.cost).then(a.name.cmp(&b.name)));

    let mut items = Vec::new();
    let mut item_names: HashMap<String, String> = HashMap::new();
    if let Some(obj) = items_v.get("data").and_then(|v| v.as_object()) {
        for (id, val) in obj {
            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or(id).trim().to_string();
            item_names.insert(id.clone(), name.clone());
            let is_component = id.starts_with("DA_Component_");
            let (recipe, recipe_names) = existing_recipes.get(id).cloned().unwrap_or_default();
            if is_component || recipe.len() == 2 {
                let prev_icon = existing_item_icons.get(id).map(String::as_str);
                items.push(ItemInfo {
                    id: id.clone(),
                    name,
                    icon_url: ddragon_icon_url(&patch, "tft-item", val, id, prev_icon),
                    is_component,
                    recipe,
                    recipe_names,
                });
            }
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    for item in &mut items {
        item.recipe_names = item.recipe.iter().map(|id| item_names.get(id).cloned()
            .ok_or_else(|| anyhow::anyhow!("Missing recipe component {id}"))).collect::<anyhow::Result<Vec<_>>>()?;
    }

    let mut traits = Vec::new();
    if let Some(obj) = traits_v.get("data").and_then(|v| v.as_object()) {
        for (id, val) in obj {
            if !existing_trait_bps.contains_key(id) { continue; }
            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or(id).trim().to_string();
            let (breakpoints, prev_icon) = existing_trait_bps.get(id).cloned().unwrap_or_default();
            traits.push(TraitInfo {
                id: id.clone(),
                name,
                icon_url: ddragon_icon_url(&patch, "tft-trait", val, id, Some(&prev_icon)),
                breakpoints,
            });
        }
    }
    traits.sort_by(|a, b| a.name.cmp(&b.name));
    let renamed_traits: HashMap<_, _> = existing.traits.iter().filter_map(|old| {
        traits.iter().find(|new| new.id == old.id).map(|new| (old.name.as_str(), new.name.clone()))
    }).collect();
    for champion in &mut champions {
        for name in &mut champion.traits {
            if let Some(new) = renamed_traits.get(name.as_str()) { *name = new.clone(); }
        }
    }

    let set_number = existing.set_number;

    let aug_tiers = parse_augment_tiers(&ta_augs_v);
    let mut aug_names: HashMap<String, String> = HashMap::new();
    let previous_augments: HashMap<_, _> = existing.augments.iter().map(|a| (a.id.as_str(), a)).collect();
    let mut imported = std::collections::HashSet::new();
    let mut augments = Vec::new();
    if let Some(obj) = augs_v.get("data").and_then(|v| v.as_object()) {
        for (id, val) in obj {
            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or(id).trim().to_string();
            let desc = val
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim()
                .to_string();
            aug_names.insert(id.clone(), name.clone());
            if aug_tiers.contains_key(id) || previous_augments.contains_key(id.as_str())
            {
                imported.insert(id.as_str());
                let t = aug_tiers.get(id);
                let prev_icon = previous_augments.get(id.as_str()).map(|a| a.icon_url.as_str());
                augments.push(AugmentInfo {
                    id: id.clone(),
                    name,
                    icon_url: ddragon_icon_url(&patch, "tft-augment", val, id, prev_icon),
                    description: plain_tooltip(&desc),
                    tier: t.map(|x| x.0.clone()),
                    rarity: t.map(|x| x.1.clone()).unwrap_or_default(),
                    stage_tiers: t.map(|x| x.2.clone()).unwrap_or_default(),
                });
            }
        }
    }
    for (id, (tier, rarity, stage_tiers)) in aug_tiers {
        if imported.contains(id.as_str()) { continue; }
        let previous = previous_augments.get(id.as_str());
        let name = previous.map_or_else(|| humanize_api(&id), |a| a.name.clone());
        aug_names.insert(id.clone(), name.clone());
        augments.push(AugmentInfo {
            id, name,
            icon_url: previous.map_or_else(String::new, |a| a.icon_url.clone()),
            description: previous.map_or_else(String::new, |a| a.description.clone()),
            tier: Some(tier), rarity, stage_tiers,
        });
    }
    augments.sort_by(|a, b| a.name.cmp(&b.name));

    let comps = parse_tftacademy_guides(
        &ta_comps_v,
        &champ_map,
        &item_names,
        &aug_names,
        &planner_lookup,
        set_number,
    )?;

    if champions.is_empty() || comps.is_empty() {
        anyhow::bail!("Synced dataset was incomplete");
    }

    let dataset = TftDataset {
        schema_version: DATASET_SCHEMA_VERSION,
        patch,
        set_number,
        locale: "vi_VN".to_string(),
        champions,
        items,
        traits,
        augments,
        comps,
    };
    anyhow::ensure!(dataset.items.len() == existing.items.len() && dataset.traits.len() == existing.traits.len(), "Item recipes or trait metadata are incomplete");
    dataset.validate()?;
    Ok(dataset)
}

fn parse_augment_tiers(root: &Value) -> HashMap<String, (String, String, BTreeMap<String, String>)> {
    let mut out: HashMap<String, (String, String, BTreeMap<String, String>)> = HashMap::new();
    let Some(lists) = root.get("augments_tierlists").and_then(|v| v.as_array()) else {
        return out;
    };
    for tl in lists {
        let rarity = match tl.get("augmenttier").and_then(|v| v.as_u64()) {
            Some(1) => "Bạc",
            Some(2) => "Vàng",
            Some(3) => "Kim Cương",
            _ => "",
        }
        .to_string();
        let stage = tl
            .get("stage")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if let Some(tiers) = tl.get("tier").and_then(|v| v.as_object()) {
            for (tier_label, arr) in tiers {
                if let Some(ids) = arr.as_array() {
                    for id in ids.iter().filter_map(|v| v.as_str()) {
                        let entry = out.entry(id.to_string()).or_insert_with(|| {
                            (tier_label.clone(), rarity.clone(), BTreeMap::new())
                        });
                        if tier_rank(tier_label) > tier_rank(&entry.0) {
                            entry.0 = tier_label.clone();
                        }
                        if !stage.is_empty() {
                            entry.2.insert(stage.clone(), tier_label.clone());
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn encode_team_planner_code(
    unit_apis: &[&str],
    planner_lookup: &HashMap<String, (usize, String)>,
    set_number: u8,
) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut selected: Vec<(usize, String)> = Vec::new();
    for api in unit_apis {
        let low = api.to_lowercase();
        if let Some((order, code)) = planner_lookup.get(&low) {
            if code.len() != 3 || code == "000" || !code.bytes().all(|b| b.is_ascii_hexdigit()) { return String::new(); }
            if seen.insert(low) {
                selected.push((*order, code.clone()));
            }
        }
    }
    selected.sort_by_key(|x| x.0);
    if selected.is_empty() || selected.len() > 10 {
        return String::new();
    }
    let pad = "000".repeat(10 - selected.len());
    let body: String = selected.into_iter().map(|(_, c)| c).collect();
    format!("02{body}{pad}TFTSet{set_number}")
}

fn parse_tftacademy_guides(
    root: &Value,
    champ_map: &HashMap<String, (String, u8)>,
    item_names: &HashMap<String, String>,
    aug_names: &HashMap<String, String>,
    planner_lookup: &HashMap<String, (usize, String)>,
    set_number: u8,
) -> anyhow::Result<Vec<MetaComp>> {
    let guides = root.get("guides").and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("Missing TFTAcademy guides array"))?;
    guides.iter().map(|g| {
        let text = |key: &str| -> anyhow::Result<String> {
            g.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
                .map(str::to_owned).ok_or_else(|| anyhow::anyhow!("Missing guide {key}"))
        };
        let slug = text("compSlug")?;
        let map_units = |key: &str| -> anyhow::Result<Vec<CompUnit>> {
            let Some(value) = g.get(key) else { return Ok(Vec::new()); };
            let arr = value.as_array().ok_or_else(|| anyhow::anyhow!("Invalid {key} for {slug}"))?;
            arr.iter().map(|u| {
                let api = u.get("apiName").and_then(Value::as_str)
                    .ok_or_else(|| anyhow::anyhow!("Missing unit API name in {slug}"))?;
                let (name, cost) = champ_map.get(&api.to_lowercase())
                    .ok_or_else(|| anyhow::anyhow!("Unknown unit {api}; regenerate the bundled dataset"))?;
                let stars = match u.get("stars") {
                    None => 2,
                    Some(v) => v.as_u64().and_then(|n| u8::try_from(n).ok())
                        .filter(|n| (1..=3).contains(n)).ok_or_else(|| anyhow::anyhow!("Invalid stars in {slug}"))?,
                };
                let board_index = match u.get("boardIndex") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(v.as_i64().and_then(|n| i32::try_from(n).ok())
                        .filter(|n| (0..28).contains(n)).ok_or_else(|| anyhow::anyhow!("Invalid board index in {slug}"))?),
                };
                let items = match u.get("items") {
                    None => Vec::new(),
                    Some(v) => v.as_array().ok_or_else(|| anyhow::anyhow!("Invalid items in {slug}"))?
                        .iter().map(|v| {
                            let id = v.as_str().ok_or_else(|| anyhow::anyhow!("Invalid item ID in {slug}"))?;
                            Ok(CompUnitItem { id: id.into(), name: item_names.get(id).cloned().unwrap_or_else(|| humanize_api(id)) })
                        }).collect::<anyhow::Result<Vec<_>>>()?,
                };
                Ok(CompUnit { api_name: api.into(), name: name.clone(), cost: *cost, stars, board_index, items })
            }).collect()
        };
        let core_units = map_units("finalComp")?;
        let core_refs: Vec<_> = core_units.iter().map(|u| u.api_name.as_str()).collect();
        let mut seen_augments = std::collections::HashSet::new();
        let augments = g.get("augments").and_then(Value::as_array).map(|arr| arr.iter()
            .filter(|a| !a.get("disabled").and_then(Value::as_bool).unwrap_or(false))
            .filter_map(|a| a.get("apiName").and_then(Value::as_str))
            .map(|id| aug_names.get(id).cloned().unwrap_or_else(|| humanize_api(id)))
            .filter(|name| seen_augments.insert(name.clone())).collect()).unwrap_or_default();
        let tips = g.get("tips").and_then(Value::as_array).map(|arr| arr.iter().filter_map(|t| {
            let tip = t.get("tip")?.as_str()?.trim();
            if tip.is_empty() { return None; }
            Some(CompTip { stage: t.get("stage").and_then(Value::as_str).unwrap_or_default().into(), tip: tip.into() })
        }).collect()).unwrap_or_default();
        Ok(MetaComp {
            title: text("title")?, tier: g.get("tier").and_then(Value::as_str).unwrap_or("B").into(),
            style: g.get("style").and_then(Value::as_str).unwrap_or_default().into(),
            difficulty: g.get("difficulty").and_then(Value::as_str).unwrap_or_default().into(),
            team_planner_code: encode_team_planner_code(&core_refs, planner_lookup, set_number),
            early_units: map_units("earlyComp")?, slug, stats: None, core_units, augments, tips,
        })
    }).collect()
}

fn humanize_api(api: &str) -> String {
    let mut s = api;
    for prefix in ["DA_19_", "DA_Component_", "DA_Artifact_", "DA_", "TFT19_", "TFT_Item_"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    let s = s.strip_suffix("19").unwrap_or(s);
    s.replace('_', " ").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sync_sources() -> SyncSources {
        serde_json::from_str(include_str!("../tests/fixtures/sync_sources.json")).unwrap()
    }

    #[test]
    fn cached_upstream_schema_preserves_planner_order_and_localized_metadata() {
        let original = TftCatalog::load_bundled().unwrap().dataset;
        let mut sources = sync_sources();
        sources.champions["data"]["OLD_SET_CHAMPION"] = serde_json::json!({"name": "Other set", "cost": 3});
        let component = original.items.iter().find(|i| i.is_component).unwrap();
        sources.items["data"][&component.id]["name"] = serde_json::json!("Tên mảnh mới");
        let trait_info = &original.traits[0];
        sources.traits["data"][&trait_info.id]["name"] = serde_json::json!("Tên hệ mới");
        for payload in [&mut sources.champions, &mut sources.items, &mut sources.traits, &mut sources.augments] {
            payload["version"] = serde_json::json!("19.1.0");
        }
        let updated = parse_synced_dataset(&original, sources).unwrap();
        assert_eq!(updated.patch, "19.1.0");
        assert_eq!(updated.champions.len(), 94);
        assert_eq!(updated.comps.len(), 1);
        assert_eq!(updated.comps[0].team_planner_code, original.comps[0].team_planner_code);
        assert_eq!(updated.comps[0].augments, original.comps[0].augments);
        assert!(updated.comps[0].augments.len() > 6);
        assert_eq!(updated.augments.len(), original.augments.len());
        let emblem = updated.items.iter().find(|i| i.id == "TFT_Emblem_CHANGEME").unwrap();
        assert_eq!(emblem.recipe, ["DA_Component_FryingPan", "DA_Component_TearOfTheGoddess"]);
        assert!(updated.champions.iter().any(|c| c.id == "DA_Sona19" && c.unlock_hint.starts_with("Cấp 10 trở lên")));
        assert!(updated.items.iter().filter(|i| i.recipe.contains(&component.id)).all(|i| i.recipe_names.contains(&"Tên mảnh mới".into())));
        assert!(updated.champions.iter().any(|c| c.traits.contains(&"Tên hệ mới".into())));
        updated.validate().unwrap();
    }

    #[test]
    fn sync_rejects_missing_sources_and_wrapping_unit_numbers() {
        let original = TftCatalog::load_bundled().unwrap().dataset;
        let mut sources = sync_sources(); sources.items = Value::Null;
        assert!(parse_synced_dataset(&original, sources).is_err());
        let mut sources = sync_sources(); sources.traits["version"] = serde_json::json!("19.2.0");
        let result = parse_synced_dataset(&original, sources).unwrap_err();
        assert!(result.to_string().contains("nhiều bản"));
        let mut sources = sync_sources(); sources.augment_tiers = serde_json::json!({});
        assert!(parse_synced_dataset(&original, sources).is_err());
        for (field, value) in [("stars", serde_json::json!(258)), ("boardIndex", serde_json::json!(4294967296u64)), ("apiName", serde_json::json!("UNKNOWN_NEW_UNIT"))] {
            let mut sources = sync_sources(); sources.comps["guides"][0]["finalComp"][0][field] = value;
            assert!(parse_synced_dataset(&original, sources).is_err(), "{field}");
        }
    }

    #[test]
    fn legacy_cache_cannot_hide_the_corrected_bundle() {
        let bundle = TftCatalog::load_bundled().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dataset.json");
        let mut legacy = serde_json::to_value(&bundle.dataset).unwrap();
        legacy["schemaVersion"] = serde_json::json!(2);
        legacy["comps"][0]["augments"].as_array_mut().unwrap().truncate(6);
        let bytes = serde_json::to_vec(&legacy).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let loaded = TftCatalog::load_with_override(Some(&path)).unwrap();
        assert_eq!(loaded.dataset.comps[0].augments, bundle.dataset.comps[0].augments);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn tooltip_formatting_preserves_lines_and_comparison_symbols() {
        assert_eq!(plain_tooltip("<Rules>5 < 7<br/>Nhận vàng</> <img id=\"Icon\"/>"), "5 < 7\nNhận vàng");
        assert_eq!(plain_tooltip("Chỉ số < 3"), "Chỉ số < 3");
    }

    #[test]
    fn bundled_dataset_loads_set19_vietnamese() {
        let cat = TftCatalog::load_bundled().expect("load bundled dataset");
        assert_eq!(cat.dataset.set_number, 19);
        assert!(cat.dataset.champions.len() >= 90);
        assert!(cat.dataset.comps.len() >= 40);
        assert!(cat.dataset.augments.len() >= 300);
        assert!(cat.dataset.items.iter().filter(|i| i.recipe.len() == 2).count() >= 36);
        assert!(cat.dataset.champions.iter().filter(|c| !c.traits.is_empty()).count() >= 90);
        assert!(cat.dataset.traits.iter().filter(|t| !t.breakpoints.is_empty()).count() >= 45);
        assert_eq!(cat.dataset.comps.iter().filter(|c| !c.team_planner_code.is_empty()).count(), 53);
        cat.dataset.validate().expect("valid dataset and planner codes");
        assert!(!cat.search_comps("Pháp Sư").is_empty());
    }

    #[test]
    fn fuzzy_match_handles_noisy_ocr_names() {
        let cat = TftCatalog::load_bundled().expect("load bundled dataset");
        let m1 = cat.match_champion("K Sante").expect("match K'Sante");
        assert_eq!(m1.champion.name, "K'Sante");

        let m2 = cat.match_champion("Ahr1").expect("match Ahri with digit noise");
        assert_eq!(m2.champion.name, "Ahri");

        let aug = cat.match_augment("Tui Do Co Dai").expect("match Túi Đồ Cỡ Đại without diacritics");
        assert_eq!(aug.augment.name, "Túi Đồ Cỡ Đại");
        assert_eq!(aug.augment.tier.as_deref(), Some("S"));

        let items = cat.search_items("cuong dao");
        assert!(items.iter().any(|i| i.name.contains("Guinsoo")));
    }
}
