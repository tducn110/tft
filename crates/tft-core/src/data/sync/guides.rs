use super::*;

pub(super) fn parse_augment_tiers(
    root: &Value,
) -> HashMap<String, (String, String, BTreeMap<String, String>)> {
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

pub(super) fn parse_tftacademy_guides(
    root: &Value,
    champ_map: &HashMap<String, (String, u8)>,
    item_names: &HashMap<String, String>,
    aug_names: &HashMap<String, String>,
    planner_lookup: &HashMap<String, (usize, String)>,
    set_number: u8,
) -> anyhow::Result<Vec<MetaComp>> {
    let guides = root
        .get("guides")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("Missing TFTAcademy guides array"))?;
    guides
        .iter()
        .map(|g| {
            let text = |key: &str| -> anyhow::Result<String> {
                g.get(key)
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .ok_or_else(|| anyhow::anyhow!("Missing guide {key}"))
            };
            let slug = text("compSlug")?;
            let map_units = |key: &str| -> anyhow::Result<Vec<CompUnit>> {
                let Some(value) = g.get(key) else {
                    return Ok(Vec::new());
                };
                let arr = value
                    .as_array()
                    .ok_or_else(|| anyhow::anyhow!("Invalid {key} for {slug}"))?;
                arr.iter()
                    .map(|u| {
                        let api = u
                            .get("apiName")
                            .and_then(Value::as_str)
                            .ok_or_else(|| anyhow::anyhow!("Missing unit API name in {slug}"))?;
                        let (name, cost) = champ_map.get(&api.to_lowercase()).ok_or_else(|| {
                            anyhow::anyhow!("Unknown unit {api}; regenerate the bundled dataset")
                        })?;
                        let stars = match u.get("stars") {
                            None => 2,
                            Some(v) => v
                                .as_u64()
                                .and_then(|n| u8::try_from(n).ok())
                                .filter(|n| (1..=3).contains(n))
                                .ok_or_else(|| anyhow::anyhow!("Invalid stars in {slug}"))?,
                        };
                        let board_index = match u.get("boardIndex") {
                            None | Some(Value::Null) => None,
                            Some(v) => Some(
                                v.as_i64()
                                    .and_then(|n| i32::try_from(n).ok())
                                    .filter(|n| (0..28).contains(n))
                                    .ok_or_else(|| {
                                        anyhow::anyhow!("Invalid board index in {slug}")
                                    })?,
                            ),
                        };
                        let items = match u.get("items") {
                            None => Vec::new(),
                            Some(v) => v
                                .as_array()
                                .ok_or_else(|| anyhow::anyhow!("Invalid items in {slug}"))?
                                .iter()
                                .map(|v| {
                                    let id = v.as_str().ok_or_else(|| {
                                        anyhow::anyhow!("Invalid item ID in {slug}")
                                    })?;
                                    Ok(CompUnitItem {
                                        id: id.into(),
                                        name: item_names
                                            .get(id)
                                            .cloned()
                                            .unwrap_or_else(|| humanize_api(id)),
                                    })
                                })
                                .collect::<anyhow::Result<Vec<_>>>()?,
                        };
                        Ok(CompUnit {
                            api_name: api.into(),
                            name: name.clone(),
                            cost: *cost,
                            stars,
                            board_index,
                            items,
                        })
                    })
                    .collect()
            };
            let core_units = map_units("finalComp")?;
            let core_refs: Vec<_> = core_units.iter().map(|u| u.api_name.as_str()).collect();
            let mut seen_augments = std::collections::HashSet::new();
            let augments = g
                .get("augments")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter(|a| !a.get("disabled").and_then(Value::as_bool).unwrap_or(false))
                        .filter_map(|a| a.get("apiName").and_then(Value::as_str))
                        .map(|id| {
                            aug_names
                                .get(id)
                                .cloned()
                                .unwrap_or_else(|| humanize_api(id))
                        })
                        .filter(|name| seen_augments.insert(name.clone()))
                        .collect()
                })
                .unwrap_or_default();
            let tips = g
                .get("tips")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|t| {
                            let tip = t.get("tip")?.as_str()?.trim();
                            if tip.is_empty() {
                                return None;
                            }
                            Some(CompTip {
                                stage: t
                                    .get("stage")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .into(),
                                tip: tip.into(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            Ok(MetaComp {
                title: text("title")?,
                tier: g.get("tier").and_then(Value::as_str).unwrap_or("B").into(),
                style: g
                    .get("style")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into(),
                difficulty: g
                    .get("difficulty")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into(),
                team_planner_code: encode_team_planner_code(&core_refs, planner_lookup, set_number),
                early_units: map_units("earlyComp")?,
                slug,
                stats: None,
                core_units,
                augments,
                tips,
            })
        })
        .collect()
}

pub(super) fn humanize_api(api: &str) -> String {
    let mut s = api;
    for prefix in [
        "DA_19_",
        "DA_Component_",
        "DA_Artifact_",
        "DA_",
        "TFT19_",
        "TFT_Item_",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    let s = s.strip_suffix("19").unwrap_or(s);
    s.replace('_', " ").trim().to_string()
}
