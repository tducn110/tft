use crate::types::{
    AugmentInfo, ChampionInfo, CompTip, CompUnit, CompUnitItem, ItemInfo, MetaComp, TftDataset,
    TraitInfo,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

mod fuzzy;
mod sync;
mod validate;

use fuzzy::{best_fuzzy_match, clean_shop_champion_text};
pub use fuzzy::{normalize_vi_text, ocr_similarity_score};
pub use sync::sync_latest_dataset;

static BUNDLED_DATASET_JSON: &str = include_str!("../../data/tft_vi_set19.json");
const DATASET_SCHEMA_VERSION: u8 = 3;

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
                        if dataset.set_number == bundled.dataset.set_number
                            && dataset.validate().is_ok()
                        {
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

    /// Exact `DA_*` api id lookup (GEP feed, board state). Case-insensitive.
    pub fn find_champion_by_id(&self, id: &str) -> Option<&ChampionInfo> {
        let id = id.trim();
        self.dataset
            .champions
            .iter()
            .find(|c| c.id.eq_ignore_ascii_case(id))
    }

    pub fn find_augment_by_id(&self, id: &str) -> Option<&AugmentInfo> {
        let id = id.trim();
        self.dataset
            .augments
            .iter()
            .find(|a| a.id.eq_ignore_ascii_case(id))
    }

    pub fn find_item_by_id(&self, id: &str) -> Option<&ItemInfo> {
        let id = id.trim();
        self.dataset
            .items
            .iter()
            .find(|i| i.id.eq_ignore_ascii_case(id))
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
                            || champ_traits.get(u.api_name.as_str()).is_some_and(|ts| {
                                ts.iter().any(|t| normalize_vi_text(t).contains(&q))
                            })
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
        anyhow::ensure!(
            set_number == self.dataset.set_number,
            "Bàn cờ thuộc set khác"
        );
        anyhow::ensure!(
            (1..=28).contains(&units.len()),
            "Bàn cờ cần từ 1 đến 28 ô có tướng"
        );
        let lookup: HashMap<_, _> = self
            .dataset
            .champions
            .iter()
            .filter_map(|champion| {
                Some((
                    champion.id.to_ascii_lowercase(),
                    (champion.planner_order?, champion.team_code.clone()),
                ))
            })
            .collect();
        anyhow::ensure!(
            units
                .iter()
                .all(|id| lookup.contains_key(&id.to_ascii_lowercase())),
            "Có tướng thiếu mã Team Planner trong danh mục hiện tại"
        );
        let unit_ids: Vec<_> = units.iter().map(String::as_str).collect();
        let code = encode_team_planner_code(&unit_ids, &lookup, set_number);
        anyhow::ensure!(
            !code.is_empty(),
            "Team Planner hỗ trợ tối đa 10 tướng khác nhau"
        );
        Ok(code)
    }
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
            if code.len() != 3 || code == "000" || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
                return String::new();
            }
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

#[cfg(test)]
mod tests {
    use super::sync::{SyncSources, parse_synced_dataset};
    use super::*;

    fn sync_sources() -> SyncSources {
        serde_json::from_str(include_str!("../../tests/fixtures/sync_sources.json")).unwrap()
    }

    #[test]
    fn cached_upstream_schema_preserves_planner_order_and_localized_metadata() {
        let original = TftCatalog::load_bundled().unwrap().dataset;
        let mut sources = sync_sources();
        sources.champions["data"]["OLD_SET_CHAMPION"] =
            serde_json::json!({"name": "Other set", "cost": 3});
        let component = original.items.iter().find(|i| i.is_component).unwrap();
        sources.items["data"][&component.id]["name"] = serde_json::json!("Tên mảnh mới");
        let trait_info = &original.traits[0];
        sources.traits["data"][&trait_info.id]["name"] = serde_json::json!("Tên hệ mới");
        for payload in [
            &mut sources.champions,
            &mut sources.items,
            &mut sources.traits,
            &mut sources.augments,
        ] {
            payload["version"] = serde_json::json!("19.1.0");
        }
        let updated = parse_synced_dataset(&original, sources).unwrap();
        assert_eq!(updated.patch, "19.1.0");
        assert_eq!(updated.champions.len(), 94);
        assert_eq!(updated.comps.len(), 1);
        assert_eq!(
            updated.comps[0].team_planner_code,
            original.comps[0].team_planner_code
        );
        assert_eq!(updated.comps[0].augments, original.comps[0].augments);
        assert!(updated.comps[0].augments.len() > 6);
        assert_eq!(updated.augments.len(), original.augments.len());
        let emblem = updated
            .items
            .iter()
            .find(|i| i.id == "TFT_Emblem_CHANGEME")
            .unwrap();
        assert_eq!(
            emblem.recipe,
            ["DA_Component_FryingPan", "DA_Component_TearOfTheGoddess"]
        );
        assert!(
            updated
                .champions
                .iter()
                .any(|c| c.id == "DA_Sona19" && c.unlock_hint.starts_with("Cấp 10 trở lên"))
        );
        assert!(
            updated
                .items
                .iter()
                .filter(|i| i.recipe.contains(&component.id))
                .all(|i| i.recipe_names.contains(&"Tên mảnh mới".into()))
        );
        assert!(
            updated
                .champions
                .iter()
                .any(|c| c.traits.contains(&"Tên hệ mới".into()))
        );
        updated.validate().unwrap();
    }

    #[test]
    fn sync_rejects_missing_sources_and_wrapping_unit_numbers() {
        let original = TftCatalog::load_bundled().unwrap().dataset;
        let mut sources = sync_sources();
        sources.items = Value::Null;
        assert!(parse_synced_dataset(&original, sources).is_err());
        let mut sources = sync_sources();
        sources.traits["version"] = serde_json::json!("19.2.0");
        let result = parse_synced_dataset(&original, sources).unwrap_err();
        assert!(result.to_string().contains("nhiều bản"));
        let mut sources = sync_sources();
        sources.augment_tiers = serde_json::json!({});
        assert!(parse_synced_dataset(&original, sources).is_err());
        for (field, value) in [
            ("stars", serde_json::json!(258)),
            ("boardIndex", serde_json::json!(4294967296u64)),
            ("apiName", serde_json::json!("UNKNOWN_NEW_UNIT")),
        ] {
            let mut sources = sync_sources();
            sources.comps["guides"][0]["finalComp"][0][field] = value;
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
        legacy["comps"][0]["augments"]
            .as_array_mut()
            .unwrap()
            .truncate(6);
        let bytes = serde_json::to_vec(&legacy).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let loaded = TftCatalog::load_with_override(Some(&path)).unwrap();
        assert_eq!(
            loaded.dataset.comps[0].augments,
            bundle.dataset.comps[0].augments
        );
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn tooltip_formatting_preserves_lines_and_comparison_symbols() {
        assert_eq!(
            plain_tooltip("<Rules>5 < 7<br/>Nhận vàng</> <img id=\"Icon\"/>"),
            "5 < 7\nNhận vàng"
        );
        assert_eq!(plain_tooltip("Chỉ số < 3"), "Chỉ số < 3");
    }

    #[test]
    fn bundled_dataset_loads_set19_vietnamese() {
        let cat = TftCatalog::load_bundled().expect("load bundled dataset");
        assert_eq!(cat.dataset.set_number, 19);
        assert!(cat.dataset.champions.len() >= 90);
        assert!(cat.dataset.comps.len() >= 40);
        assert!(cat.dataset.augments.len() >= 300);
        assert!(
            cat.dataset
                .items
                .iter()
                .filter(|i| i.recipe.len() == 2)
                .count()
                >= 36
        );
        assert!(
            cat.dataset
                .champions
                .iter()
                .filter(|c| !c.traits.is_empty())
                .count()
                >= 90
        );
        assert!(
            cat.dataset
                .traits
                .iter()
                .filter(|t| !t.breakpoints.is_empty())
                .count()
                >= 45
        );
        assert_eq!(
            cat.dataset
                .comps
                .iter()
                .filter(|c| !c.team_planner_code.is_empty())
                .count(),
            53
        );
        cat.dataset
            .validate()
            .expect("valid dataset and planner codes");
        assert!(!cat.search_comps("Pháp Sư").is_empty());
    }

    #[test]
    fn fuzzy_match_handles_noisy_ocr_names() {
        let cat = TftCatalog::load_bundled().expect("load bundled dataset");
        let m1 = cat.match_champion("K Sante").expect("match K'Sante");
        assert_eq!(m1.champion.name, "K'Sante");

        let m2 = cat
            .match_champion("Ahr1")
            .expect("match Ahri with digit noise");
        assert_eq!(m2.champion.name, "Ahri");

        let aug = cat
            .match_augment("Tui Do Co Dai")
            .expect("match Túi Đồ Cỡ Đại without diacritics");
        assert_eq!(aug.augment.name, "Túi Đồ Cỡ Đại");
        assert_eq!(aug.augment.tier.as_deref(), Some("S"));

        let items = cat.search_items("cuong dao");
        assert!(items.iter().any(|i| i.name.contains("Guinsoo")));
    }
}
