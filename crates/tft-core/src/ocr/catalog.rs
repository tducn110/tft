use super::*;

pub fn build_shop_slots(texts: &[String; 5], catalog: &TftCatalog) -> Vec<ShopSlotState> {
    texts
        .iter()
        .enumerate()
        .map(|(slot, raw)| {
            let matched = catalog.match_champion(raw);
            ShopSlotState {
                slot,
                raw_text: raw.clone(),
                matched_champion: matched.as_ref().map(|m| m.champion.name.clone()),
                matched_api_name: matched.as_ref().map(|m| m.champion.id.clone()),
                icon_url: matched
                    .as_ref()
                    .map(|m| m.champion.icon_url.clone())
                    .unwrap_or_default(),
                cost: matched.as_ref().map(|m| m.champion.cost),
                should_buy: false,
                highlight_reason: None,
            }
        })
        .collect()
}

/// Only emit augment choice state when at least one card matches a known TFT augment,
/// avoiding noisy center-screen arena text during combat rounds.
pub fn build_augment_slots(texts: &[String; 3], catalog: &TftCatalog) -> Vec<AugmentChoiceState> {
    let matches: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(slot, raw)| (slot, raw.clone(), catalog.match_augment(raw)))
        .collect();

    if !matches.iter().any(|(_, raw, m)| {
        m.is_some() || {
            let name = normalize_vi_text(raw);
            !name.is_empty()
                && catalog
                    .dataset
                    .augments
                    .iter()
                    .any(|a| normalize_vi_text(&a.name) == name)
        }
    }) {
        return Vec::new();
    }

    matches
        .into_iter()
        .map(|(slot, raw_text, matched)| AugmentChoiceState {
            slot,
            raw_text,
            matched_augment: matched.as_ref().map(|m| m.augment.name.clone()),
            icon_url: matched
                .as_ref()
                .map(|m| m.augment.icon_url.clone())
                .unwrap_or_default(),
            tier: matched.as_ref().and_then(|m| m.augment.tier.clone()),
            rarity: matched
                .as_ref()
                .map(|m| m.augment.rarity.clone())
                .unwrap_or_default(),
            description: matched
                .as_ref()
                .map(|m| m.augment.description.clone())
                .unwrap_or_default(),
            recommended: false,
            reason: None,
        })
        .collect()
}
