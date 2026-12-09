use crate::data::{TftCatalog, normalize_vi_text};
use crate::types::{
    AugmentChoiceState, ChampionCopySummary, CompSuggestion, CompUnit, EconomyAction,
    EconomyAdvice, LiveGameState, MAX_LEVEL, MetaComp, RollOdds, ShopSlotState,
};
use std::collections::{BTreeSet, HashMap};

mod annotate;
mod comps;
mod economy;

pub use annotate::{annotate_augments, annotate_shop, annotate_shop_with_copies};
pub use comps::suggest_comps;
pub use economy::{advise_economy, roll_odds_for_level};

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
        assert_eq!(
            slots[0].matched_champion.as_deref(),
            Some(carry_name.as_str())
        );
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
        assert!(
            choices[1].recommended,
            "Thợ Rèn Gậy II synergies with Ahri Alune"
        );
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

    #[test]
    fn economy_reports_xp_gold_and_shop_highlights_near_star_upgrade_copies() {
        let cat = TftCatalog::load_bundled().expect("catalog");
        let mut s = MockReader::new().current();
        s.gold = Some(54);
        s.level = Some(6);
        s.round.stage = 3;
        s.xp_current = Some(12);
        s.xp_needed = Some(24);
        let adv = advise_economy(&s, None);
        assert_eq!(adv.action, EconomyAction::LevelUp);
        assert!(adv.reason.contains("12 vàng"));

        let mut slots = vec![ShopSlotState {
            slot: 0,
            raw_text: "Ahri".to_string(),
            matched_champion: None,
            matched_api_name: None,
            icon_url: String::new(),
            cost: None,
            should_buy: false,
            highlight_reason: None,
        }];
        annotate_shop_with_copies(
            &mut slots,
            &cat,
            None,
            &[ChampionCopySummary {
                api_name: "DA_19_Ahri".into(),
                name: "Ahri".into(),
                icon_url: String::new(),
                cost: 4,
                copies: 2,
                board_count: 1,
                bench_count: 1,
                to_next_star: 1,
            }],
        );
        assert!(slots[0].should_buy);
        assert!(
            slots[0]
                .highlight_reason
                .as_deref()
                .unwrap()
                .contains("Nâng 2★")
        );
    }
}
