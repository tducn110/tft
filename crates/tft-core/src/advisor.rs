use crate::data::{TftCatalog, normalize_vi_text};
use std::collections::{BTreeSet, HashMap};

use crate::types::{
    AugmentChoiceState, CompSuggestion, CompUnit, EconomyAction, EconomyAdvice, LiveGameState, MetaComp,
    RollOdds, ShopSlotState, MAX_LEVEL,
};

const INTEREST_THRESHOLDS: [u8; 5] = [10, 20, 30, 40, 50];

/// Standard TFT shop odds `[1-cost, 2-cost, 3-cost, 4-cost, 5-cost]` by level.
/// Set 19 reference: https://tftacademy.com/tools/tables/shop-odds (checked 2026-12-08).
pub fn roll_odds_for_level(level: u8) -> RollOdds {
    let lvl = level.clamp(1, MAX_LEVEL);
    let odds = match lvl {
        1 | 2 => [100, 0, 0, 0, 0],
        3 => [75, 25, 0, 0, 0],
        4 => [55, 30, 15, 0, 0],
        5 => [45, 33, 20, 2, 0],
        6 => [30, 40, 25, 5, 0],
        7 => [16, 30, 43, 10, 1],
        8 => [15, 20, 32, 30, 3],
        9 => [10, 17, 25, 33, 15],
        10 => [5, 10, 20, 40, 25],
        _ => [1, 2, 12, 50, 35],
    };
    RollOdds { level: lvl, odds }
}

/// Vietnamese economy & tempo advisor (adapted from `tft-synapse/crates/tft-advisor/src/economy_advisor.rs`).
pub fn advise_economy(state: &LiveGameState, pinned_comp: Option<&MetaComp>) -> EconomyAdvice {
    let (gold, level) = match (state.gold, state.level) {
        (Some(gold), Some(level)) if state.connected && (1..=MAX_LEVEL).contains(&level) && state.round.is_valid() && state.hp != Some(0) => (gold, level),
        _ => return EconomyAdvice {
            action: EconomyAction::Save, action_label: "Chờ dữ liệu trận đấu".into(),
            reason: "Chưa có đủ dữ liệu hợp lệ hoặc người chơi đã bị loại".into(),
            tempo_note: String::new(), next_interest_threshold: 0, gold_to_interest: 0,
        },
    };
    let (next_threshold, gold_to_interest) = next_interest_info(gold);
    let tempo_note = tempo_checkpoint(state, pinned_comp, gold, level);

    if gold >= 2 && state.hp.is_some_and(|hp| hp > 0 && hp <= 28) {
        return EconomyAdvice {
            action: EconomyAction::Stabilize,
            action_label: "Roll ổn định ngay".to_string(),
            reason: format!(
                "Máu thấp ({} HP): ưu tiên roll nâng 2★ và ghép đủ đồ giữ máu",
                state.hp.unwrap_or_default()
            ),
            tempo_note,
            next_interest_threshold: next_threshold,
            gold_to_interest,
        };
    }

    let style = pinned_comp.map(|c| c.style.to_lowercase()).unwrap_or_default();
    let is_reroll = style.contains("reroll");
    let reroll_target = if is_reroll {
        pinned_comp.and_then(reroll_target_level)
    } else {
        None
    };

    if gold >= 54 && is_reroll && reroll_target.is_some_and(|target| level < target) && state.round.stage >= 3 {
        let target = reroll_target.unwrap_or(6);
        return EconomyAdvice {
            action: EconomyAction::LevelUp,
            action_label: format!("Đẩy cấp {target} giữ 50 vàng"),
            reason: format!(
                "Bài Reroll cần slow-roll ở cấp {target} (đang cấp {level} với {gold} vàng): mua XP trên mốc 50 vàng"
            ),
            tempo_note,
            next_interest_threshold: next_threshold,
            gold_to_interest,
        };
    }

    if gold >= 54 && (level < 8 || (style.contains("fast 9") && level < 9))
        && state.round.stage >= 3 && !is_reroll {
        return EconomyAdvice {
            action: EconomyAction::LevelUp,
            action_label: "Mua XP giữ 50 vàng".to_string(),
            reason: format!(
                "Đang có {} vàng ở cấp {}: đẩy cấp trên mốc 50 vàng để mở tỷ lệ tướng chủ lực",
                gold, level
            ),
            tempo_note,
            next_interest_threshold: next_threshold,
            gold_to_interest,
        };
    }

    if gold >= 52 && (level >= 8 || is_reroll) {
        return EconomyAdvice {
            action: EconomyAction::Roll,
            action_label: "Slow-roll trên 50 vàng".to_string(),
            reason: format!(
                "Cấp {} với {} vàng: roll phần dư trên 50 vàng để tìm chủ lực 2★/3★",
                level, gold
            ),
            tempo_note,
            next_interest_threshold: next_threshold,
            gold_to_interest,
        };
    }

    EconomyAdvice {
        action: EconomyAction::Save,
        action_label: if gold_to_interest == 0 {
            "Giữ mốc 50 vàng".to_string()
        } else {
            format!("Tích thêm {} vàng", gold_to_interest)
        },
        reason: if gold_to_interest == 0 {
            "Đã tối đa 5 vàng lợi tức mỗi vòng".to_string()
        } else {
            format!(
                "Cần thêm {} vàng để chạm mốc lợi tức {} vàng",
                gold_to_interest, next_threshold
            )
        },
        tempo_note,
        next_interest_threshold: next_threshold,
        gold_to_interest,
    }
}

fn next_interest_info(gold: u8) -> (u8, u8) {
    for &t in &INTEREST_THRESHOLDS {
        if gold < t {
            return (t, t - gold);
        }
    }
    (50, 0)
}

fn reroll_target_level(comp: &MetaComp) -> Option<u8> {
    let carry_cost = comp
        .core_units
        .iter()
        .filter(|u| u.stars >= 3 && !u.items.is_empty())
        .map(|u| u.cost)
        .min()
        .or_else(|| comp.core_units.iter().filter(|u| u.stars >= 3).map(|u| u.cost).min())?;
    Some(match carry_cost {
        0..=1 => 5,
        2 => 6,
        3 => 7,
        _ => 8,
    })
}

fn tempo_checkpoint(state: &LiveGameState, pinned_comp: Option<&MetaComp>, gold: u8, level: u8) -> String {
    let style = pinned_comp.map(|c| c.style.to_lowercase()).unwrap_or_default();
    if style.contains("reroll") {
        let target = pinned_comp.and_then(reroll_target_level);
        return match (state.round.stage, target) {
            (1 | 2, _) => "Bài Reroll: giữ kinh tế, không mua XP sớm trừ khi giữ chuỗi thắng".to_string(),
            (3, Some(t)) if level < t => format!("Bài Reroll (mục tiêu cấp {t}): tích trên 50 vàng và đẩy lên cấp {t}"),
            (_, Some(t)) => format!("Slow-roll ở cấp {t} trên 50 vàng, đẩy cấp khi đã 3★ chủ lực"),
            (3, None) => "Vòng 3-2: lên cấp 6 nếu bài cần roll 2★ 2 vàng, giữ trên 50 vàng".to_string(),
            _ => "Slow-roll đúng cấp mục tiêu trên 50 vàng, đẩy cấp khi đã 3★ chủ lực".to_string(),
        };
    }

    match (state.round.stage, state.round.round) {
        (2, 1) if level < 4 => "Nhịp chuẩn 2-1: cân nhắc lên cấp 4 nếu có khung giữ máu".to_string(),
        (2, 5..=7) if level < 5 => "Nhịp chuẩn 2-5: lên cấp 5 tự nhiên hoặc sau vòng đi chợ".to_string(),
        (3, 2) if level < 6 => "Mốc 3-2: lên cấp 6 và roll nhẹ nếu bàn quá yếu".to_string(),
        (4, 1..=2) if level < 8 => "Mốc 4-1/4-2: chuẩn bị lên cấp 8 giải ngân tìm carry 4 vàng".to_string(),
        (4, 5..=7) | (5, 1) if style.contains("fast 9") && level < 9 => {
            "Mốc Fast 9: giữ máu và lên cấp 9 xoay quanh chủ lực 5 vàng".to_string()
        }
        _ => format!("Vòng {} • Cấp {} • {} vàng", state.round.label(), level, gold),
    }
}

/// Annotate OCR/mock shop slots using the catalog and optional pinned meta comp.
pub fn annotate_shop(
    slots: &mut [ShopSlotState],
    catalog: &TftCatalog,
    pinned_comp: Option<&MetaComp>,
) {
    for slot in slots.iter_mut() {
        let lookup_name = slot.raw_text.as_str();

        if let Some(m) = catalog.match_champion(lookup_name) {
            slot.matched_champion = Some(m.champion.name.clone());
            slot.matched_api_name = Some(m.champion.id.clone());
            slot.icon_url = m.champion.icon_url.clone();
            slot.cost = Some(m.champion.cost);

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
                    slot.highlight_reason = Some("Tướng chủ lực đội hình".to_string());
                } else if in_early {
                    slot.should_buy = true;
                    slot.highlight_reason = Some("Tướng giữ máu Early".to_string());
                } else {
                    slot.should_buy = false;
                    slot.highlight_reason = None;
                }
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
        let fits_comp = pinned_comp.is_some_and(|c| {
            c.augments
                .iter()
                .any(|a| normalize_vi_text(a) == norm_aug)
        });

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
                if [&comp.core_units, &comp.early_units].into_iter().any(|units| {
                    units.iter()
                        .map(|u| u.api_name.to_ascii_lowercase())
                        .filter(|id| champ_traits.get(id).is_some_and(|traits| traits.iter().any(|t| t == name)))
                        .collect::<BTreeSet<_>>()
                        .len() >= min
                }) {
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
                .count() as f32 * 2.2;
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
        roster_b.total_cmp(roster_a)
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| b.matched_units.len().cmp(&a.matched_units.len()))
            .then_with(|| a.slug.cmp(&b.slug))
    });
    ranked.into_iter().take(limit).map(|(_, suggestion)| suggestion).collect()
}

fn matches_unit(unit: &CompUnit, candidates: &BTreeSet<(String, String)>) -> bool {
    let name = normalize_vi_text(&unit.name);
    candidates.iter().any(|(id, normalized_name)| {
        if id.is_empty() || unit.api_name.is_empty() {
            *normalized_name == name
        } else {
            unit.api_name.eq_ignore_ascii_case(id)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock_reader::MockReader;

    #[test]
    fn economy_advisor_handles_level_up_stabilize_and_save() {
        let mock = MockReader::new();
        let mut s = mock.current();
        s.gold = Some(54);
        s.level = Some(6);
        s.round.stage = 3;
        s.hp = Some(70);
        let adv = advise_economy(&s, None);
        assert_eq!(adv.action, EconomyAction::LevelUp);

        s.hp = Some(22);
        let low = advise_economy(&s, None);
        assert_eq!(low.action, EconomyAction::Stabilize);

        s.hp = Some(85);
        s.gold = Some(26);
        let save = advise_economy(&s, None);
        assert_eq!(save.action, EconomyAction::Save);
        assert_eq!(save.next_interest_threshold, 30);
        assert_eq!(save.gold_to_interest, 4);
    }

    #[test]
    fn shop_advisor_highlights_pinned_comp_units() {
        let cat = TftCatalog::load_bundled().expect("catalog");
        let comp = cat.dataset.comps.first().expect("first comp");
        let carry_name = comp.core_units[0].name.clone();
        let mut slots = vec![ShopSlotState {
            slot: 0,
            raw_text: carry_name.clone(),
            matched_champion: None,
            matched_api_name: None,
            icon_url: String::new(),
            cost: None,
            should_buy: false,
            highlight_reason: None,
        }];
        annotate_shop(&mut slots, &cat, Some(comp));
        assert!(slots[0].should_buy);
        assert_eq!(slots[0].matched_champion.as_deref(), Some(carry_name.as_str()));
    }

    #[test]
    fn augment_advisor_picks_highest_tier_and_synergy() {
        let cat = TftCatalog::load_bundled().expect("catalog");
        let comp = cat.find_comp("set-19-ahri-alune").expect("ahri alune");
        let mut choices = vec![
            AugmentChoiceState {
                slot: 0,
                raw_text: "Xứng Đáng Chờ Đợi".to_string(),
                matched_augment: None,
                icon_url: String::new(),
                tier: None,
                rarity: String::new(),
                description: String::new(),
                recommended: false,
                reason: None,
            },
            AugmentChoiceState {
                slot: 1,
                raw_text: "Thợ Rèn Gậy II".to_string(),
                matched_augment: None,
                icon_url: String::new(),
                tier: None,
                rarity: String::new(),
                description: String::new(),
                recommended: false,
                reason: None,
            },
            AugmentChoiceState {
                slot: 2,
                raw_text: "Túi Đồ Cỡ Đại".to_string(),
                matched_augment: None,
                icon_url: String::new(),
                tier: None,
                rarity: String::new(),
                description: String::new(),
                recommended: false,
                reason: None,
            },
        ];
        annotate_augments(&mut choices, &cat, "3-2", Some(comp));
        assert!(choices[1].recommended, "Thợ Rèn Gậy II synergies with Ahri Alune");
        assert_eq!(choices[2].tier.as_deref(), Some("S"));
    }

    #[test]
    fn suggest_comps_ranks_matching_shop_units_first() {
        let cat = TftCatalog::load_bundled().expect("catalog");
        let mut state = MockReader::new().step(); // Stage 3-2 with Ahri, Leona, Malzahar, Viego
        annotate_shop(&mut state.shop, &cat, None);
        let top = suggest_comps(&state, &cat, 3);
        assert_eq!(top.len(), 3);
        assert!(top[0].matched_units.len() >= 2);
    }
}
