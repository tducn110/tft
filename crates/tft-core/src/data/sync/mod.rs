use super::*;

mod guides;

use guides::{humanize_api, parse_augment_tiers, parse_tftacademy_guides};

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
    let champs_v: Value = client
        .get(format!("{dd_base}/tft-champion.json"))
        .send()?
        .error_for_status()?
        .json()?;
    let items_v: Value = client
        .get(format!("{dd_base}/tft-item.json"))
        .send()?
        .error_for_status()?
        .json()?;
    let traits_v: Value = client
        .get(format!("{dd_base}/tft-trait.json"))
        .send()?
        .error_for_status()?
        .json()?;
    let augs_v: Value = client
        .get(format!("{dd_base}/tft-augments.json"))
        .send()?
        .error_for_status()?
        .json()?;

    let ta_comps_v: Value = client
        .get(format!(
            "https://tftacademy.com/api/tierlist/comps?set={}",
            existing.set_number
        ))
        .send()?
        .error_for_status()?
        .json()?;
    let ta_augs_v: Value = client
        .get(format!(
            "https://tftacademy.com/api/tierlist/augments?set={}",
            existing.set_number
        ))
        .send()?
        .error_for_status()?
        .json()?;

    parse_synced_dataset(
        existing,
        SyncSources {
            champions: champs_v,
            items: items_v,
            traits: traits_v,
            augments: augs_v,
            comps: ta_comps_v,
            augment_tiers: ta_augs_v,
        },
    )
}

#[derive(serde::Deserialize)]
pub(super) struct SyncSources {
    pub(super) champions: Value,
    pub(super) items: Value,
    pub(super) traits: Value,
    pub(super) augments: Value,
    pub(super) comps: Value,
    pub(super) augment_tiers: Value,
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

pub(super) fn parse_synced_dataset(
    existing: &TftDataset,
    sources: SyncSources,
) -> anyhow::Result<TftDataset> {
    let SyncSources {
        champions: champs_v,
        items: items_v,
        traits: traits_v,
        augments: augs_v,
        comps: ta_comps_v,
        augment_tiers: ta_augs_v,
    } = sources;
    let versions = [&champs_v, &items_v, &traits_v, &augs_v].map(|source| {
        source
            .get("version")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
    });
    let patch = versions[0]
        .filter(|version| versions.iter().all(|v| *v == Some(*version)))
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Nguồn Data Dragon thiếu phiên bản hoặc chứa dữ liệu từ nhiều bản khác nhau"
            )
        })?
        .to_owned();
    anyhow::ensure!(
        ta_augs_v
            .get("augments_tierlists")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty()),
        "Augment tier metadata is incomplete"
    );
    let mut existing_recipes: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::new();
    let mut existing_item_icons: HashMap<String, String> = HashMap::new();
    for item in &existing.items {
        existing_item_icons.insert(item.id.clone(), item.icon_url.clone());
        if item.recipe.len() == 2 {
            existing_recipes.insert(
                item.id.clone(),
                (item.recipe.clone(), item.recipe_names.clone()),
            );
        }
    }

    let mut existing_champs: HashMap<String, (Vec<String>, String, String, Option<usize>, String)> =
        HashMap::new();
    for c in &existing.champions {
        existing_champs.insert(
            c.id.to_lowercase(),
            (
                c.traits.clone(),
                c.team_code.clone(),
                c.unlock_hint.clone(),
                c.planner_order,
                c.icon_url.clone(),
            ),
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
            if !existing_champs.contains_key(&id.to_lowercase()) {
                continue;
            }
            let name = val
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(id)
                .trim()
                .to_string();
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
    anyhow::ensure!(
        champions.len() == existing.champions.len(),
        "Champion roster changed or is incomplete; regenerate the bundled dataset"
    );
    for unit in existing
        .comps
        .iter()
        .flat_map(|c| c.core_units.iter().chain(&c.early_units))
    {
        champ_map
            .entry(unit.api_name.to_lowercase())
            .or_insert_with(|| (unit.name.clone(), unit.cost));
    }
    champions.sort_by(|a, b| a.cost.cmp(&b.cost).then(a.name.cmp(&b.name)));

    let mut items = Vec::new();
    let mut item_names: HashMap<String, String> = HashMap::new();
    if let Some(obj) = items_v.get("data").and_then(|v| v.as_object()) {
        for (id, val) in obj {
            let name = val
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(id)
                .trim()
                .to_string();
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
        item.recipe_names = item
            .recipe
            .iter()
            .map(|id| {
                item_names
                    .get(id)
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("Missing recipe component {id}"))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
    }

    let mut traits = Vec::new();
    if let Some(obj) = traits_v.get("data").and_then(|v| v.as_object()) {
        for (id, val) in obj {
            if !existing_trait_bps.contains_key(id) {
                continue;
            }
            let name = val
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(id)
                .trim()
                .to_string();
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
    let renamed_traits: HashMap<_, _> = existing
        .traits
        .iter()
        .filter_map(|old| {
            traits
                .iter()
                .find(|new| new.id == old.id)
                .map(|new| (old.name.as_str(), new.name.clone()))
        })
        .collect();
    for champion in &mut champions {
        for name in &mut champion.traits {
            if let Some(new) = renamed_traits.get(name.as_str()) {
                *name = new.clone();
            }
        }
    }

    let set_number = existing.set_number;

    let aug_tiers = parse_augment_tiers(&ta_augs_v);
    let mut aug_names: HashMap<String, String> = HashMap::new();
    let previous_augments: HashMap<_, _> = existing
        .augments
        .iter()
        .map(|a| (a.id.as_str(), a))
        .collect();
    let mut imported = std::collections::HashSet::new();
    let mut augments = Vec::new();
    if let Some(obj) = augs_v.get("data").and_then(|v| v.as_object()) {
        for (id, val) in obj {
            let name = val
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(id)
                .trim()
                .to_string();
            let desc = val
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim()
                .to_string();
            aug_names.insert(id.clone(), name.clone());
            if aug_tiers.contains_key(id) || previous_augments.contains_key(id.as_str()) {
                imported.insert(id.as_str());
                let t = aug_tiers.get(id);
                let prev_icon = previous_augments
                    .get(id.as_str())
                    .map(|a| a.icon_url.as_str());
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
        if imported.contains(id.as_str()) {
            continue;
        }
        let previous = previous_augments.get(id.as_str());
        let name = previous.map_or_else(|| humanize_api(&id), |a| a.name.clone());
        aug_names.insert(id.clone(), name.clone());
        augments.push(AugmentInfo {
            id,
            name,
            icon_url: previous.map_or_else(String::new, |a| a.icon_url.clone()),
            description: previous.map_or_else(String::new, |a| a.description.clone()),
            tier: Some(tier),
            rarity,
            stage_tiers,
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
    anyhow::ensure!(
        dataset.items.len() == existing.items.len()
            && dataset.traits.len() == existing.traits.len(),
        "Item recipes or trait metadata are incomplete"
    );
    dataset.validate()?;
    Ok(dataset)
}
