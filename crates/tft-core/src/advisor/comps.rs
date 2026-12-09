use super::*;

/// Prefer teams the player can build from their current roster and active traits.
pub fn suggest_comps(
    state: &LiveGameState,
    catalog: &TftCatalog,
    limit: usize,
) -> Vec<CompSuggestion> {
    if !state.connected || state.hp == Some(0) || limit == 0 {
        return Vec::new();
    }

    let owned: BTreeSet<_> = state
        .board
        .known_units
        .iter()
        .map(|u| (u.api_name.to_ascii_lowercase(), normalize_vi_text(&u.name)))
        .collect();
    let shop: BTreeSet<_> = state
        .shop
        .iter()
        .filter_map(|slot| {
            let name = slot.matched_champion.as_deref()?;
            let id = slot.matched_api_name.as_deref().unwrap_or_default();
            Some((id.to_ascii_lowercase(), normalize_vi_text(name)))
        })
        .collect();
    let augments: BTreeSet<_> = state
        .augments
        .iter()
        .filter_map(|a| a.matched_augment.as_deref().map(normalize_vi_text))
        .collect();
    let active_traits: Vec<_> = catalog
        .dataset
        .traits
        .iter()
        .filter_map(|info| {
            let min = *info.breakpoints.iter().filter(|&&n| n > 0).min()?;
            state
                .board
                .observed_traits
                .iter()
                .any(|tr| {
                    tr.id.eq_ignore_ascii_case(&info.id) && tr.count.is_some_and(|n| n >= min)
                })
                .then_some((info.name.as_str(), usize::from(min)))
        })
        .collect();

    let item_recipes: HashMap<&str, &[String]> = catalog
        .dataset
        .items
        .iter()
        .filter(|i| !i.is_component && i.recipe.len() == 2)
        .map(|i| (i.id.as_str(), i.recipe.as_slice()))
        .collect();
    let observed_items: Vec<_> = state
        .board
        .observed_items
        .iter()
        .fold(BTreeSet::new(), |mut acc, it| {
            acc.insert((it.id.clone(), it.is_component));
            acc
        })
        .into_iter()
        .collect();

    let champ_traits: HashMap<_, _> = catalog
        .dataset
        .champions
        .iter()
        .map(|c| (c.id.to_ascii_lowercase(), c.traits.as_slice()))
        .collect();
    let mut ranked: Vec<_> = catalog
        .dataset
        .comps
        .iter()
        .filter_map(|comp| {
            let mut roster_score = 0.0_f32;
            let mut shop_score = 0.0;
            let mut matched_units = Vec::new();
            let mut matched_owned_units = Vec::new();
            let mut matched_shop_units = Vec::new();
            let mut seen = BTreeSet::new();

            for (units, weight) in [(&comp.core_units, 2.5), (&comp.early_units, 1.4)] {
                for unit in units {
                    if !seen.insert(unit.api_name.to_ascii_lowercase()) {
                        continue;
                    }
                    if matches_unit(unit, &owned) {
                        roster_score += weight;
                        matched_owned_units.push(unit.name.clone());
                    } else if matches_unit(unit, &shop) {
                        shop_score += weight;
                        matched_shop_units.push(unit.name.clone());
                    } else {
                        continue;
                    }
                    if !matched_units.contains(&unit.name) {
                        matched_units.push(unit.name.clone());
                    }
                }
            }

            let mut matched_traits = Vec::new();
            for &(name, min) in &active_traits {
                if [&comp.core_units, &comp.early_units]
                    .into_iter()
                    .any(|units| {
                        units
                            .iter()
                            .map(|u| u.api_name.to_ascii_lowercase())
                            .filter(|id| {
                                champ_traits
                                    .get(id)
                                    .is_some_and(|traits| traits.iter().any(|t| t == name))
                            })
                            .collect::<BTreeSet<_>>()
                            .len()
                            >= min
                    })
                {
                    roster_score += 1.2;
                    matched_traits.push(name.to_string());
                }
            }

            let bis_ids: BTreeSet<&str> = comp
                .core_units
                .iter()
                .flat_map(|u| u.items.iter().map(|it| it.id.as_str()))
                .collect();
            let mut item_score = 0.0_f32;
            for (item_id, is_comp) in &observed_items {
                if !is_comp && bis_ids.contains(item_id.as_str()) {
                    item_score += 0.8;
                } else if *is_comp
                    && bis_ids.iter().any(|bis| {
                        item_recipes
                            .get(bis)
                            .is_some_and(|rec| rec.iter().any(|c| c == item_id))
                    })
                {
                    item_score += 0.35;
                }
            }

            let augment_score = augments
                .iter()
                .filter(|name| comp.augments.iter().any(|a| normalize_vi_text(a) == **name))
                .count() as f32
                * 2.2;
            if roster_score + shop_score + augment_score + item_score == 0.0 {
                return None;
            }

            let tier_score = match comp.tier.as_str() {
                "S" => 1.5,
                "A" => 0.8,
                _ => 0.2,
            };
            let suggestion = CompSuggestion {
                slug: comp.slug.clone(),
                title: comp.title.clone(),
                tier: comp.tier.clone(),
                style: comp.style.clone(),
                score: roster_score + shop_score + augment_score + item_score + tier_score,
                matched_units,
                matched_owned_units,
                matched_shop_units,
                matched_traits,
            };
            Some((roster_score, suggestion))
        })
        .collect();

    ranked.sort_by(|(roster_a, a), (roster_b, b)| {
        roster_b
            .total_cmp(roster_a)
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| b.matched_units.len().cmp(&a.matched_units.len()))
            .then_with(|| a.slug.cmp(&b.slug))
    });
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, suggestion)| suggestion)
        .collect()
}

pub(super) fn matches_unit(unit: &CompUnit, candidates: &BTreeSet<(String, String)>) -> bool {
    let name = normalize_vi_text(&unit.name);
    candidates.iter().any(|(id, normalized_name)| {
        if id.is_empty() || unit.api_name.is_empty() {
            *normalized_name == name
        } else {
            unit.api_name.eq_ignore_ascii_case(id)
        }
    })
}
