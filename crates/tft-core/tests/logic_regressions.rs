use std::collections::HashMap;
use tft_core::*;

#[test]
fn numeric_ocr_ignores_label_letters_and_rejects_invalid_numbers() {
    for (text, expected) in [
        ("Level 6", 6),
        ("Gold 52", 52),
        ("Vàng 52", 52),
        ("Cấp 8", 8),
        ("Level6", 6),
        ("Cấp8", 8),
        ("Vàng52", 52),
        ("4O", 40),
        ("I", 1),
    ] {
        assert_eq!(parse_uint_text(text, 0, 255), Some(expected), "{text}");
    }
    for text in ["Gold", "Level", "roll", "-5", "99999999999999999999"] {
        assert_eq!(parse_uint_text(text, 0, 255), None, "{text}");
    }
    assert_eq!(parse_uint_text("11", 1, 10), None);
    assert_eq!(parse_uint_text("Cấp11", 1, MAX_LEVEL), Some(11));
    for text in ["13-21", "3-20", "-3-2"] {
        assert_eq!(parse_stage_text(text), None, "{text}");
    }
    assert_eq!(
        parse_stage_text("Vòng 3 - 2"),
        Some(RoundInfo { stage: 3, round: 2 })
    );
}

#[test]
fn invalid_calibration_never_panics_or_produces_a_crop() {
    let frame = image::RgbaImage::new(64, 64);
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -1.0] {
        let mut cal = HudCalibration::default();
        cal.scale_x = value;
        assert!(cal.validate().is_err());
        assert!(crop_region(&frame, cal.gold, &cal).is_none());
    }
    let mut cal = HudCalibration::default();
    cal.stage.w = 0.0;
    assert!(cal.validate().is_err());
    cal.stage.w = f32::NAN;
    assert!(cal.stage.to_pixel_rect(1920, 1080).is_none());
}

#[test]
fn valid_extreme_transforms_stay_in_bounds() {
    for offset in [-f32::MAX, -1.0, 0.0, 1.0, f32::MAX] {
        for scale in [f32::MIN_POSITIVE, 0.5, 1.0, 2.0, f32::MAX] {
            let mut cal = HudCalibration::default();
            cal.offset_x = offset;
            cal.scale_x = scale;
            cal.validate().unwrap();
            let r = cal.gold.adjusted(&cal).unwrap();
            let (x, y, w, h) = r.to_pixel_rect(3840, 2160).unwrap();
            assert!(x + w <= 3840 && y + h <= 2160);
        }
    }
}

#[test]
fn partial_api_payload_keeps_missing_values_unknown() {
    let raw = serde_json::json!({"activePlayer": {"level": 6}, "gameData": {"gameTime": 10.0, "gameMode": "TFT"}});
    let state = parse_allgamedata_json(&raw).unwrap();
    assert_eq!(state.level, Some(6));
    assert_eq!(state.gold, None);
    assert_eq!(state.hp, None);
    let mut level_eleven = raw.clone();
    level_eleven["activePlayer"]["level"] = serde_json::json!(11);
    assert_eq!(
        parse_allgamedata_json(&level_eleven).unwrap().level,
        Some(11)
    );
    for bad in [
        serde_json::json!({"activePlayer": {}, "gameData": {"gameTime": 10}}),
        serde_json::json!({"activePlayer": {"level": 6}, "gameData": {"gameTime": -1}}),
        serde_json::json!({"activePlayer": {"level": 6}, "gameData": {"gameTime": 1, "gameMode": "CLASSIC"}}),
        serde_json::json!({"activePlayer": {"level": 999, "currentGold": -4, "health": 999}, "gameData": {"gameTime": 1}}),
    ] {
        assert!(parse_allgamedata_json(&bad).is_err(), "{bad}");
    }
    assert_eq!(game_time_to_stage_round(f64::NAN), RoundInfo::default());
    assert_eq!(game_time_to_stage_round(-1.0), RoundInfo::default());
}

#[test]
fn economy_requires_data_and_does_not_spend_below_fifty() {
    let mut state = LiveGameState::disconnected();
    assert_eq!(advise_economy(&state, None).next_interest_threshold, 0);
    state = MockReader::new().step();
    state.level = Some(6);
    state.hp = Some(70);
    for gold in [50, 51, 52, 53] {
        state.gold = Some(gold);
        assert_eq!(advise_economy(&state, None).action, EconomyAction::Save);
    }
    state.gold = None;
    assert_eq!(advise_economy(&state, None).next_interest_threshold, 0);
    state.gold = Some(54);
    state.hp = Some(0);
    assert_eq!(advise_economy(&state, None).next_interest_threshold, 0);
}

#[test]
fn economy_respects_reroll_and_fast_nine_styles() {
    let cat = TftCatalog::load_bundled().unwrap();
    let mut comp = cat.dataset.comps[0].clone();
    let mut state = MockReader::new().step();
    state.gold = Some(54);
    comp.style = "Reroll".into();
    assert_eq!(
        advise_economy(&state, Some(&comp)).action,
        EconomyAction::Roll
    );
    comp.style = "Fast 9".into();
    state.level = Some(8);
    assert_eq!(
        advise_economy(&state, Some(&comp)).action,
        EconomyAction::LevelUp
    );
    for level in 0..=u8::MAX {
        let odds = roll_odds_for_level(level);
        assert_eq!(odds.odds.iter().map(|n| *n as u16).sum::<u16>(), 100);
        assert!((1..=MAX_LEVEL).contains(&odds.level));
    }
}

#[test]
fn annotations_clear_old_matches_and_do_not_guess_ambiguous_variants() {
    let cat = TftCatalog::load_bundled().unwrap();
    let comp = &cat.dataset.comps[0];
    let mut shop = build_shop_slots(
        &["Ahri".into(), "".into(), "".into(), "".into(), "".into()],
        &cat,
    );
    annotate_shop(&mut shop, &cat, Some(comp));
    assert!(shop[0].should_buy);
    shop[0].raw_text.clear();
    annotate_shop(&mut shop, &cat, Some(comp));
    assert!(
        shop[0].matched_champion.is_none()
            && shop[0].matched_api_name.is_none()
            && shop[0].cost.is_none()
            && !shop[0].should_buy
    );
    let mut choices = build_augment_slots(&["Túi Đồ Cỡ Đại".into(), "".into(), "".into()], &cat);
    annotate_augments(&mut choices, &cat, "3-2", None);
    choices[0].raw_text.clear();
    annotate_augments(&mut choices, &cat, "3-2", None);
    assert!(
        choices[0].matched_augment.is_none()
            && choices[0].tier.is_none()
            && choices[0].description.is_empty()
            && !choices[0].recommended
    );
    assert!(cat.match_champion("Akali").is_none());
    assert!(
        cat.match_champion("garbage garbage garbage ahri garbage garbage garbage")
            .is_none()
    );
    let ambiguous = build_augment_slots(
        &["Nhân Bản".into(), "Hộp Mù".into(), "Cộng Mệt Nghỉ!".into()],
        &cat,
    );
    assert_eq!(ambiguous.len(), 3);
    assert!(
        ambiguous
            .iter()
            .all(|a| a.matched_augment.is_none() && a.tier.is_none())
    );
    assert_eq!(ambiguous[0].raw_text, "Nhân Bản");
}

#[test]
fn duplicate_shop_cards_do_not_inflate_comp_scores() {
    let cat = TftCatalog::load_bundled().unwrap();
    let mut state = MockReader::new().current();
    state.shop.truncate(1);
    annotate_shop(&mut state.shop, &cat, None);
    let before = suggest_comps(&state, &cat, 53);
    state.shop.push(state.shop[0].clone());
    let after = suggest_comps(&state, &cat, 53);
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(
            (&a.slug, a.score, &a.matched_units),
            (&b.slug, b.score, &b.matched_units)
        );
    }
    state.hp = Some(0);
    assert!(suggest_comps(&state, &cat, 3).is_empty());
    state.hp = Some(80);
    state.shop.clear();
    state.augments.clear();
    state.board = Default::default();
    assert!(suggest_comps(&state, &cat, 3).is_empty());
}

#[test]
fn comp_suggestions_prioritize_known_roster_and_active_traits_over_shop() {
    let mut cat = TftCatalog::load_bundled().unwrap();
    let roster_comp = "set-19-ahri-alune";
    let shop_comp = "set-19-vayne-graves";
    cat.dataset
        .comps
        .retain(|c| c.slug == roster_comp || c.slug == shop_comp);
    let mut state = MockReader::new().current();
    state.augments.clear();
    state.shop = build_shop_slots(
        &["Ahri", "Gnar", "Vayne", "Taric", "Graves"].map(str::to_string),
        &cat,
    );
    let field = vec![OccupiedSlot::cv(4, 2)];
    let bench = vec![OccupiedSlot::cv(0, 1)];
    let inspected_field = build_board_state(
        None,
        false,
        field.clone(),
        bench.clone(),
        "1/2 Biên Đạo",
        "Leona",
        &cat,
    );
    state.board = build_board_state(
        Some(&inspected_field),
        true,
        field.clone(),
        bench,
        "1/2 Biên Đạo",
        "Ahri",
        &cat,
    );

    let top = suggest_comps(&state, &cat, 1).remove(0);
    assert_eq!(top.slug, roster_comp);
    assert_eq!(top.matched_owned_units, ["Leona", "Ahri"]);
    assert!(
        top.matched_shop_units.is_empty(),
        "owned Ahri is only counted once"
    );
    assert!(
        top.matched_traits.is_empty(),
        "1/2 is below the activation breakpoint"
    );

    state.board = build_board_state(
        Some(&state.board),
        true,
        field.clone(),
        vec![],
        "1/2 Biên Đạo",
        "",
        &cat,
    );
    assert!(
        state.board.known_units.is_empty(),
        "the bench changed within the round"
    );
    assert_eq!(suggest_comps(&state, &cat, 1)[0].slug, shop_comp);

    state.board = build_board_state(
        Some(&state.board),
        true,
        field,
        vec![],
        "2/3 Biên Đạo",
        "",
        &cat,
    );
    let top = suggest_comps(&state, &cat, 1).remove(0);
    assert_eq!(top.slug, roster_comp);
    assert_eq!(top.matched_traits, ["Biên Đạo"]);
    assert_eq!(top.matched_shop_units, ["Ahri"]);
}

#[test]
fn augment_stage_uses_explicit_all_tier_before_best_other_stage() {
    let mut cat = TftCatalog::load_bundled().unwrap();
    let augment = cat
        .dataset
        .augments
        .iter_mut()
        .find(|a| a.name == "Túi Đồ Cỡ Đại")
        .unwrap();
    augment.tier = Some("S".into());
    augment.stage_tiers = [("All".into(), "C".into()), ("4-2".into(), "S".into())]
        .into_iter()
        .collect();
    let mut choices = build_augment_slots(&["Túi Đồ Cỡ Đại".into(), "".into(), "".into()], &cat);
    annotate_augments(&mut choices, &cat, "3-2", None);
    assert_eq!(choices[0].tier.as_deref(), Some("C"));
    assert!(!choices[0].recommended);
}

#[test]
fn planner_encoding_preserves_authoritative_order_and_rejects_partial_codes() {
    let cat = TftCatalog::load_bundled().unwrap();
    let mut lookup: HashMap<_, _> = cat
        .dataset
        .champions
        .iter()
        .map(|c| {
            (
                c.id.to_lowercase(),
                (c.planner_order.unwrap(), c.team_code.clone()),
            )
        })
        .collect();
    for comp in &cat.dataset.comps {
        let units: Vec<_> = comp
            .core_units
            .iter()
            .map(|u| u.api_name.as_str())
            .collect();
        assert_eq!(
            data::encode_team_planner_code(&units, &lookup, 19),
            comp.team_planner_code
        );
    }
    let units: Vec<_> = cat
        .dataset
        .champions
        .iter()
        .take(11)
        .map(|c| c.id.as_str())
        .collect();
    assert!(data::encode_team_planner_code(&units, &lookup, 19).is_empty());
    lookup.get_mut(&units[0].to_lowercase()).unwrap().1 = "not-hex".into();
    assert!(data::encode_team_planner_code(&units[..1], &lookup, 19).is_empty());
}

#[test]
fn custom_board_code_checks_the_set_and_every_unit() {
    let cat = TftCatalog::load_bundled().unwrap();
    let expected = cat.dataset.champions[0].id.clone();
    let set = cat.dataset.set_number;
    let code = cat
        .custom_team_code(set, std::slice::from_ref(&expected))
        .unwrap();
    assert_eq!(
        cat.custom_team_code(set, &[expected.clone(), expected.clone()])
            .unwrap(),
        code
    );
    assert!(
        cat.custom_team_code(set, &[expected.clone(), "unknown".into()])
            .is_err()
    );
    assert!(cat.custom_team_code(set + 1, &[expected]).is_err());
    let eleven: Vec<_> = cat
        .dataset
        .champions
        .iter()
        .take(11)
        .map(|c| c.id.clone())
        .collect();
    assert!(cat.custom_team_code(set, &eleven).is_err());
    assert!(cat.custom_team_code(set, &[]).is_err());
}

#[test]
fn corrupt_and_incompatible_caches_fall_back_without_overwriting_user_file() {
    let cat = TftCatalog::load_bundled().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dataset.json");
    let mut bad = cat.dataset.clone();
    bad.set_number += 1;
    save_json_atomic(&path, &bad).unwrap();
    let old = std::fs::read(&path).unwrap();
    assert_eq!(
        TftCatalog::load_with_override(Some(&path))
            .unwrap()
            .dataset
            .set_number,
        19
    );
    assert_eq!(std::fs::read(&path).unwrap(), old);
    bad = cat.dataset.clone();
    bad.champions.push(bad.champions[0].clone());
    assert!(bad.validate().is_err());
    bad = cat.dataset.clone();
    bad.items[0].recipe[0] = "unknown".into();
    assert!(bad.validate().is_err());
    bad = cat.dataset.clone();
    bad.comps[0].core_units[0].board_index = Some(28);
    assert!(bad.validate().is_err());
}

#[test]
fn ocr_matching_and_numeric_parsers_survive_borders_cost_badges_and_ocr_confusables() {
    let cat = TftCatalog::load_bundled().unwrap();
    assert_eq!(
        cat.match_champion("| Zac 4").map(|m| m.champion.name),
        Some("Zac".into())
    );
    assert_eq!(
        cat.match_champion("| Vi 1").map(|m| m.champion.name),
        Some("Vi".into())
    );
    assert_eq!(
        cat.match_champion("Ahr1").map(|m| m.champion.name),
        Some("Ahri".into())
    );
    assert_eq!(
        cat.match_augment("Th Rèn Gy Il").map(|m| m.augment.name),
        Some("Thợ Rèn Gậy II".into())
    );
    assert_eq!(
        cat.match_augment("Tui D C D1").map(|m| m.augment.name),
        Some("Túi Đồ Cỡ Đại".into())
    );

    assert_eq!(parse_uint_text("| 46", 0, 255), Some(46));
    assert_eq!(parse_uint_text("12/20 Cấp 6", 1, MAX_LEVEL), Some(6));
    assert_eq!(parse_uint_text("E L", 1, MAX_LEVEL), None);
    assert_eq!(parse_uint_text("|", 0, 255), None);
    assert_eq!(
        parse_stage_text("Vòng 3 2"),
        Some(RoundInfo { stage: 3, round: 2 })
    );
    assert_eq!(parse_stage_text("54 6"), None);
}

#[test]
fn reroll_economy_checks_carry_target_level_and_suggest_comps_credits_observed_items() {
    let mut cat = TftCatalog::load_bundled().unwrap();
    let mut comp = cat.dataset.comps[0].clone();
    comp.style = "Reroll".into();
    comp.core_units[0].cost = 3;
    comp.core_units[0].stars = 3;
    let mut state = MockReader::new().step();
    state.round = RoundInfo { stage: 3, round: 2 };
    state.gold = Some(54);
    state.level = Some(5);
    assert_eq!(
        advise_economy(&state, Some(&comp)).action,
        EconomyAction::LevelUp
    );
    state.level = Some(7);
    assert_eq!(
        advise_economy(&state, Some(&comp)).action,
        EconomyAction::Roll
    );

    // Observed items break ties or surface a matching comp when no board/shop overlap exists.
    let target = cat
        .dataset
        .comps
        .iter()
        .find(|c| c.core_units.iter().any(|u| !u.items.is_empty()))
        .unwrap()
        .clone();
    let item = target
        .core_units
        .iter()
        .flat_map(|u| &u.items)
        .next()
        .unwrap()
        .clone();
    cat.dataset.comps.retain(|c| c.slug == target.slug);
    let mut item_state = LiveGameState::disconnected();
    item_state.connected = true;
    item_state.hp = Some(80);
    item_state.board.observed_items = vec![ObservedItem {
        id: item.id.clone(),
        name: item.name.clone(),
        icon_url: String::new(),
        is_component: false,
        count: 1,
        slots: Vec::new(),
    }];
    let recs = suggest_comps(&item_state, &cat, 3);
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].slug, target.slug);
}
