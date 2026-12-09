use super::*;

/// Annotate OCR/mock shop slots using the catalog and optional pinned meta comp.
pub fn annotate_shop(
    slots: &mut [ShopSlotState],
    catalog: &TftCatalog,
    pinned_comp: Option<&MetaComp>,
) {
    annotate_shop_with_copies(slots, catalog, pinned_comp, &[]);
}

/// Annotate shop slots using the catalog, optional pinned comp, and owned champion copy counts
/// so near-upgrade pairs (`to_next_star == 1`) are surfaced immediately.
pub fn annotate_shop_with_copies(
    slots: &mut [ShopSlotState],
    catalog: &TftCatalog,
    pinned_comp: Option<&MetaComp>,
    champion_copies: &[ChampionCopySummary],
) {
    for slot in slots.iter_mut() {
        let lookup_name = slot.raw_text.as_str();

        if let Some(m) = catalog.match_champion(lookup_name) {
            slot.matched_champion = Some(m.champion.name.clone());
            slot.matched_api_name = Some(m.champion.id.clone());
            slot.icon_url = m.champion.icon_url.clone();
            slot.cost = Some(m.champion.cost);

            let copy_hint = champion_copies
                .iter()
                .find(|c| c.api_name.eq_ignore_ascii_case(&m.champion.id) && c.to_next_star == 1)
                .map(|c| {
                    if c.copies < 3 {
                        "Nâng 2★ ngay!"
                    } else {
                        "Nâng 3★ ngay!"
                    }
                });

            if let Some(comp) = pinned_comp {
                let norm_champ = normalize_vi_text(&m.champion.name);
                let in_core = comp.core_units.iter().any(|u| {
                    u.api_name == m.champion.id || normalize_vi_text(&u.name) == norm_champ
                });
                let in_early = comp.early_units.iter().any(|u| {
                    u.api_name == m.champion.id || normalize_vi_text(&u.name) == norm_champ
                });
                if in_core {
                    slot.should_buy = true;
                    slot.highlight_reason = Some(match copy_hint {
                        Some(h) => format!("Tướng chủ lực · {h}"),
                        None => "Tướng chủ lực đội hình".to_string(),
                    });
                } else if in_early {
                    slot.should_buy = true;
                    slot.highlight_reason = Some(match copy_hint {
                        Some(h) => format!("Giữ máu Early · {h}"),
                        None => "Tướng giữ máu Early".to_string(),
                    });
                } else if let Some(h) = copy_hint {
                    slot.should_buy = true;
                    slot.highlight_reason = Some(h.to_string());
                } else {
                    slot.should_buy = false;
                    slot.highlight_reason = None;
                }
            } else if let Some(h) = copy_hint {
                slot.should_buy = true;
                slot.highlight_reason = Some(h.to_string());
            } else {
                slot.should_buy = false;
                slot.highlight_reason = None;
            }
        } else {
            slot.matched_champion = None;
            slot.matched_api_name = None;
            slot.icon_url.clear();
            slot.cost = None;
            slot.should_buy = false;
            slot.highlight_reason = None;
        }
    }
}

/// Score & recommend the top augment choice(s) strictly from TFTAcademy Tier + Comp Synergy
/// No winrate or average placement numbers are displayed.
pub fn annotate_augments(
    choices: &mut [AugmentChoiceState],
    catalog: &TftCatalog,
    stage_label: &str,
    pinned_comp: Option<&MetaComp>,
) {
    if choices.is_empty() {
        return;
    }

    let mut scores: Vec<(usize, i32)> = Vec::with_capacity(choices.len());
    for (idx, choice) in choices.iter_mut().enumerate() {
        let lookup = choice.raw_text.as_str();

        let Some(matched) = catalog.match_augment(lookup) else {
            choice.matched_augment = None;
            choice.icon_url.clear();
            choice.tier = None;
            choice.rarity.clear();
            choice.description.clear();
            choice.recommended = false;
            choice.reason = None;
            continue;
        };

        let stage_tier = matched
            .augment
            .stage_tiers
            .get(stage_label)
            .or_else(|| matched.augment.stage_tiers.get("All"))
            .or(matched.augment.tier.as_ref())
            .cloned();

        choice.matched_augment = Some(matched.augment.name.clone());
        choice.icon_url = matched.augment.icon_url.clone();
        choice.tier = stage_tier.clone();
        choice.rarity = matched.augment.rarity.clone();
        choice.description = matched.augment.description.clone();
        choice.recommended = false;

        let tier_pts = match stage_tier.as_deref() {
            Some("S") => 40,
            Some("A") => 30,
            Some("B") => 20,
            Some("C") => 10,
            _ => 5,
        };

        let norm_aug = normalize_vi_text(&matched.augment.name);
        let fits_comp = pinned_comp
            .is_some_and(|c| c.augments.iter().any(|a| normalize_vi_text(a) == norm_aug));

        let total = tier_pts + if fits_comp { 25 } else { 0 };
        choice.reason = Some(match (fits_comp, stage_tier.as_deref()) {
            (true, Some(t)) => format!("Hợp bài đang ghim • Hạng {t}"),
            (true, None) => "Hợp bài đang ghim".to_string(),
            (false, Some(t)) => format!("Hạng {t} (TFTAcademy)"),
            (false, None) => "Đã nhận diện lõi".to_string(),
        });
        scores.push((idx, total));
    }

    if let Some(&(_, best_score)) = scores.iter().max_by_key(|x| x.1) {
        if best_score >= 20 {
            for (idx, score) in scores {
                if score == best_score {
                    choices[idx].recommended = true;
                }
            }
        }
    }
}
