pub mod cv;
pub mod identity;
pub mod parsers;
pub mod positioning;

pub use cv::{
    detect_augment_modal_cv, detect_item_slot_occupied, detect_slot_unit, scan_board_and_bench_cv,
    scan_item_bench_cv,
};
pub use identity::{
    BoardIdentityContext, CursorSlotContext, HexVisualClassifier, reconcile_slot_identities,
    resolve_cursor_slot,
};
pub use parsers::{
    parse_inspected_unit, parse_lobby_sidebar_text, parse_observed_items, parse_trait_panel_text,
};
pub use positioning::evaluate_board_positioning;

use crate::data::TftCatalog;
use crate::types::{BoardState, InspectedUnit, ObservedItem, OccupiedSlot};
use std::collections::BTreeMap;

/// Merge CV hex/bench presence with Trait Tracker and Unit Inspect OCR (legacy stateless wrapper).
pub fn build_board_state(
    prev: Option<&BoardState>,
    same_round: bool,
    cv_hexes: Vec<OccupiedSlot>,
    cv_bench: Vec<OccupiedSlot>,
    trait_text: &str,
    inspect_text: &str,
    catalog: &TftCatalog,
) -> BoardState {
    let ctx = BoardIdentityContext {
        prev_board: prev,
        same_round,
        ..Default::default()
    };
    build_board_state_with_identity(cv_hexes, cv_bench, trait_text, inspect_text, &ctx, catalog)
}

/// Full multi-signal Board Reconstruction: fuses CV occupancy/stars, Shop-buy tracking,
/// drag-move transitions, cursor-to-hex right-click inspect binding, Trait Tracker constraint
/// solving, and observed item names into `BoardState`.
pub fn build_board_state_with_identity(
    cv_hexes: Vec<OccupiedSlot>,
    cv_bench: Vec<OccupiedSlot>,
    trait_text: &str,
    inspect_text: &str,
    ctx: &BoardIdentityContext<'_>,
    catalog: &TftCatalog,
) -> BoardState {
    let prev = ctx.prev_board;
    let same_round = ctx.same_round;

    let mut occupied_hexes = if !cv_hexes.is_empty() {
        cv_hexes
    } else if same_round || ctx.preserve_board_on_transition {
        prev.map(|p| p.occupied_hexes.clone()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut bench_slots = cv_bench;

    let mut observed_traits = parse_trait_panel_text(trait_text, catalog);
    if observed_traits.is_empty() && same_round {
        if let Some(p) = prev {
            observed_traits = p.observed_traits.clone();
        }
    }

    let inspected_unit = parse_inspected_unit(inspect_text, catalog);

    reconcile_slot_identities(
        &mut occupied_hexes,
        &mut bench_slots,
        &observed_traits,
        inspected_unit.as_ref(),
        ctx,
        catalog,
    );

    let same_slots = prev.is_some_and(|p| {
        occupied_hexes.len() == p.occupied_hexes.len()
            && occupied_hexes
                .iter()
                .zip(&p.occupied_hexes)
                .all(|(a, b)| a.index == b.index && a.stars == b.stars)
            && bench_slots.len() == p.bench_slots.len()
            && bench_slots
                .iter()
                .zip(&p.bench_slots)
                .all(|(a, b)| a.index == b.index && a.stars == b.stars)
            && observed_traits
                .iter()
                .map(|t| (&t.id, t.count))
                .eq(p.observed_traits.iter().map(|t| (&t.id, t.count)))
    });

    let mut known_map: BTreeMap<String, InspectedUnit> = if same_round && same_slots {
        prev.map(|p| {
            p.known_units
                .iter()
                .cloned()
                .map(|u| (u.api_name.to_lowercase(), u))
                .collect()
        })
        .unwrap_or_default()
    } else {
        BTreeMap::new()
    };

    // Every identified hex or bench unit also populates known_units for Comp Suggestions & Pivot Finder.
    for slot in occupied_hexes.iter().chain(bench_slots.iter()) {
        if let Some(ref id) = slot.unit {
            known_map
                .entry(id.api_name.to_lowercase())
                .or_insert_with(|| InspectedUnit {
                    api_name: id.api_name.clone(),
                    name: id.name.clone(),
                    icon_url: id.icon_url.clone(),
                    cost: id.cost,
                });
        }
    }

    if let Some(ref unit) = inspected_unit {
        known_map.insert(unit.api_name.to_lowercase(), unit.clone());
    }

    // Unique 1-breakpoint traits unambiguously identify their owner champion on the board.
    for tr in &observed_traits {
        if !catalog.dataset.traits.iter().any(|info| {
            info.id == tr.id && info.breakpoints.contains(&1) && tr.count.is_some_and(|n| n > 0)
        }) {
            continue;
        }
        let matching_champs: Vec<_> = catalog
            .dataset
            .champions
            .iter()
            .filter(|c| c.traits.iter().any(|ct| ct == &tr.name))
            .collect();
        if matching_champs.len() == 1 {
            let ch = matching_champs[0];
            known_map
                .entry(ch.id.to_lowercase())
                .or_insert_with(|| InspectedUnit {
                    api_name: ch.id.clone(),
                    name: ch.name.clone(),
                    icon_url: ch.icon_url.clone(),
                    cost: ch.cost,
                });
        }
    }

    let mut item_map: BTreeMap<String, ObservedItem> = if same_round {
        prev.map(|p| {
            p.observed_items
                .iter()
                .cloned()
                .map(|it| (it.id.clone(), it))
                .collect()
        })
        .unwrap_or_default()
    } else {
        BTreeMap::new()
    };
    for it in parse_observed_items(inspect_text, catalog) {
        item_map.entry(it.id.clone()).or_insert(it);
    }

    BoardState {
        occupied_hexes,
        bench_slots,
        observed_traits,
        inspected_unit,
        known_units: known_map.into_values().collect(),
        item_bench_count: prev.filter(|_| same_round).map(|p| p.item_bench_count).unwrap_or(0),
        observed_items: item_map.into_values().collect(),
        positioning: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{HexIdentitySource, HexMatchStatus, HudCalibration, ShopSlotState, SlotIdentity};
    use image::{Rgba, RgbaImage};

    fn draw_synthetic_unit_crop(stars: u8) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(84, 54, Rgba([18, 24, 34, 255]));
        for x in 16..68 {
            img.put_pixel(x, 17, Rgba([15, 20, 28, 255]));
            img.put_pixel(x, 18, Rgba([52, 210, 112, 255]));
            img.put_pixel(x, 19, Rgba([48, 204, 108, 255]));
            img.put_pixel(x, 20, Rgba([15, 20, 28, 255]));
        }
        match stars {
            3 => {
                for y in 10..15 {
                    for x in 10..30 {
                        img.put_pixel(x, y, Rgba([248, 205, 62, 255]));
                    }
                }
            }
            2 => {
                for y in 10..15 {
                    for x in 12..24 {
                        img.put_pixel(x, y, Rgba([214, 220, 228, 255]));
                    }
                }
            }
            _ => {}
        }
        img
    }

    fn empty_shop() -> Vec<ShopSlotState> {
        (0..5)
            .map(|slot| ShopSlotState {
                slot,
                raw_text: String::new(),
                matched_champion: None,
                matched_api_name: None,
                icon_url: String::new(),
                cost: None,
                should_buy: false,
                highlight_reason: None,
            })
            .collect()
    }

    #[test]
    fn detects_occupied_hex_and_distinguishes_one_two_three_stars() {
        let empty = RgbaImage::from_pixel(84, 54, Rgba([42, 165, 90, 255]));
        assert_eq!(detect_slot_unit(&empty), None, "unframed green arena floor must not trigger");
        assert_eq!(detect_slot_unit(&draw_synthetic_unit_crop(1)), Some(1));
        assert_eq!(detect_slot_unit(&draw_synthetic_unit_crop(2)), Some(2));
        assert_eq!(detect_slot_unit(&draw_synthetic_unit_crop(3)), Some(3));
    }

    #[test]
    fn parses_vietnamese_trait_panel_and_unique_trait_champion_inference() {
        let cat = TftCatalog::load_bundled().expect("catalog");
        let traits = parse_trait_panel_text("4 K/DA\n2/4 Biên Đạo\n1 Synthwave", &cat);
        let names: Vec<_> = traits.iter().map(|t| (t.name.as_str(), t.count)).collect();
        assert!(names.contains(&("K/DA", Some(4))));
        assert!(names.contains(&("Biên Đạo", Some(2))));
        assert!(names.contains(&("Synthwave", Some(1))));

        let board = build_board_state(
            None,
            false,
            vec![OccupiedSlot::cv(4, 2), OccupiedSlot::cv(27, 1)],
            vec![OccupiedSlot::cv(0, 1)],
            "4 K/DA\n1 Synthwave",
            "Ahri",
            &cat,
        );
        assert_eq!(board.occupied_hexes.len(), 2);
        assert_eq!(board.inspected_unit.as_ref().map(|u| u.name.as_str()), Some("Ahri"));
        assert!(board.known_units.iter().any(|u| u.name == "Garen"), "Synthwave uniquely identifies Garen");
        assert!(board.known_units.iter().any(|u| u.name == "Ahri"));

        let comp = cat.find_comp("set-19-ahri-alune").unwrap();
        let pos = evaluate_board_positioning(&board, comp, &cat);
        assert_eq!(pos.matched_count, 2);
        assert!(pos.summary.contains("Alune"));
    }

    #[test]
    fn parses_right_sidebar_lobby_hp_and_item_bench_cv_and_observed_items() {
        let cat = TftCatalog::load_bundled().expect("catalog");
        let sidebar = "tducn 84\nRivalOne 72\nAhri 100\nPlayerThree 0\n";
        let parsed = parse_lobby_sidebar_text(sidebar, &cat);
        assert_eq!(
            parsed,
            vec![
                ("tducn".to_string(), Some(84)),
                ("RivalOne".to_string(), Some(72)),
                ("PlayerThree".to_string(), Some(0)),
            ]
        );
        let inspect_blob = "tducn 84\nAhri\nNgọn Giáo Shojin\nKiếm B.F.\n";
        let unit = parse_inspected_unit(inspect_blob, &cat).expect("Ahri detected in multiline inspect");
        assert_eq!(unit.name, "Ahri");
        let items = parse_observed_items(inspect_blob, &cat);
        assert!(items.iter().any(|i| i.name == "Ngọn Giáo Shojin"));
        assert!(items.iter().any(|i| i.name == "Kiếm B.F." && i.is_component));

        let empty_tile = RgbaImage::from_pixel(36, 24, Rgba([22, 28, 40, 255]));
        assert!(!detect_item_slot_occupied(&empty_tile));
        let mut filled_tile = empty_tile.clone();
        for y in 4..20 {
            for x in 8..28 {
                filled_tile.put_pixel(x, y, Rgba([235, 180, 48, 255]));
            }
        }
        assert!(detect_item_slot_occupied(&filled_tile));
    }

    #[test]
    fn multi_signal_identity_tracks_shop_buy_drag_move_cursor_inspect_trait_solver_and_wrong_unit() {
        let cat = TftCatalog::load_bundled().expect("catalog");
        let ahri = cat.match_champion("Ahri").unwrap().champion;
        let gnar = cat.match_champion("Gnar").unwrap().champion;
        let cal = HudCalibration::default();

        // 1. Shop Buy Track: Ahri (4g) bought from slot 0 -> gold drops 40->36 -> bench[0] becomes 1★ Ahri
        let mut prev_shop = empty_shop();
        prev_shop[0].raw_text = "Ahri".to_string();
        prev_shop[0].matched_champion = Some(ahri.name.clone());
        prev_shop[0].matched_api_name = Some(ahri.id.clone());
        prev_shop[0].cost = Some(ahri.cost);
        let curr_shop = empty_shop();

        let prev_board = BoardState::default();
        let after_buy = build_board_state_with_identity(
            vec![],
            vec![OccupiedSlot::cv(0, 1)],
            "",
            "",
            &BoardIdentityContext {
                prev_board: Some(&prev_board),
                prev_shop: &prev_shop,
                curr_shop: &curr_shop,
                prev_gold: Some(40),
                curr_gold: Some(40 - ahri.cost),
                cursor: CursorSlotContext::default(),
                same_round: true,
                preserve_board_on_transition: false,
            },
            &cat,
        );
        let bench_unit = after_buy.bench_slots[0].unit.as_ref().expect("Ahri bound to bench[0]");
        assert_eq!(bench_unit.name, "Ahri");
        assert_eq!(bench_unit.source, HexIdentitySource::ShopBuyTrack);

        // 2. Drag Move Track: move 1★ Ahri from bench[0] to board hex 27
        let after_drag = build_board_state_with_identity(
            vec![OccupiedSlot::cv(27, 1)],
            vec![],
            "",
            "",
            &BoardIdentityContext {
                prev_board: Some(&after_buy),
                prev_shop: &curr_shop,
                curr_shop: &curr_shop,
                prev_gold: Some(36),
                curr_gold: Some(36),
                cursor: CursorSlotContext::default(),
                same_round: true,
                preserve_board_on_transition: false,
            },
            &cat,
        );
        let hex_unit = after_drag.occupied_hexes[0].unit.as_ref().expect("Ahri moved to hex 27");
        assert_eq!(hex_unit.name, "Ahri");
        assert_eq!(hex_unit.source, HexIdentitySource::DragMoveTrack);

        // 3. Cursor Inspect Binder: right-click on hex 4 shows Gnar in inspect panel -> binds Gnar to hex 4
        let hex4_rect = cal.board_hexes[4];
        let cursor_on_hex4 = resolve_cursor_slot(
            Some((hex4_rect.x + hex4_rect.w / 2.0, hex4_rect.y + hex4_rect.h / 2.0)),
            &cal,
        );
        assert_eq!(cursor_on_hex4.hovered_hex, Some(4));

        let after_inspect = build_board_state_with_identity(
            vec![OccupiedSlot::cv(4, 1), OccupiedSlot::cv(27, 1)],
            vec![],
            "",
            &gnar.name,
            &BoardIdentityContext {
                prev_board: Some(&after_drag),
                prev_shop: &curr_shop,
                curr_shop: &curr_shop,
                prev_gold: Some(36),
                curr_gold: Some(36),
                cursor: cursor_on_hex4,
                same_round: true,
                preserve_board_on_transition: false,
            },
            &cat,
        );
        let hex4_unit = after_inspect.occupied_hexes[0].unit.as_ref().expect("Gnar bound to hex 4");
        assert_eq!(hex4_unit.name, gnar.name);
        assert_eq!(hex4_unit.source, HexIdentitySource::CursorInspect);

        // 4. evaluate_board_positioning detects Exact on Ahri's hex & WrongUnit when Gnar stands on a non-Gnar target hex!
        let comp = cat.find_comp("set-19-ahri-alune").unwrap();
        let pos = evaluate_board_positioning(&after_inspect, comp, &cat);
        let ahri_target = comp.core_units.iter().find(|u| u.name == "Ahri").unwrap();
        if let Some(ahri_idx) = ahri_target.board_index {
            let mut exact_board = after_inspect.clone();
            exact_board.occupied_hexes = vec![
                OccupiedSlot {
                    index: ahri_idx as u8,
                    stars: 2,
                    unit: Some(SlotIdentity {
                        api_name: ahri.id.clone(),
                        name: ahri.name.clone(),
                        icon_url: String::new(),
                        cost: ahri.cost,
                        source: HexIdentitySource::CursorInspect,
                        confidence: 0.95,
                    }),
                },
                OccupiedSlot {
                    index: comp.core_units.iter().find(|u| u.name != "Ahri" && u.board_index.is_some()).unwrap().board_index.unwrap() as u8,
                    stars: 1,
                    unit: Some(SlotIdentity {
                        api_name: gnar.id.clone(),
                        name: gnar.name.clone(),
                        icon_url: String::new(),
                        cost: gnar.cost,
                        source: HexIdentitySource::CursorInspect,
                        confidence: 0.95,
                    }),
                },
            ];
            let checked = evaluate_board_positioning(&exact_board, comp, &cat);
            assert!(checked.markers.iter().any(|m| m.board_index == ahri_idx as u8 && m.match_status == HexMatchStatus::Exact));
            assert!(checked.markers.iter().any(|m| m.match_status == HexMatchStatus::WrongUnit && m.detected_unit_name.as_deref() == Some(gnar.name.as_str())));
            assert!(checked.summary.contains("Sai tướng"));
        }
        assert!(pos.target_count > 0);

        // 5. Trait Solver: when 1 unknown hex remains and unique trait "1 Synthwave" is active -> binds Garen
        let solved = build_board_state_with_identity(
            vec![OccupiedSlot::cv(4, 1)],
            vec![],
            "1 Synthwave",
            "",
            &BoardIdentityContext::default(),
            &cat,
        );
        let solved_unit = solved.occupied_hexes[0].unit.as_ref().expect("Garen solved by unique trait");
        assert_eq!(solved_unit.name, "Garen");
        assert_eq!(solved_unit.source, HexIdentitySource::TraitSolver);
    }

    #[test]
    fn detect_augment_modal_cv_distinguishes_3_card_banners_from_arena_floor() {
        let cal = HudCalibration::default();
        let blank = RgbaImage::from_pixel(1920, 1080, Rgba([22, 48, 34, 255]));
        assert!(!detect_augment_modal_cv(&blank, &cal));

        let mut modal = blank;
        for rect in cal.augment_slots {
            let (rx, ry, rw, rh) = rect.to_pixel_rect(1920, 1080).unwrap();
            for y in ry..ry + rh {
                for x in rx..rx + rw {
                    modal.put_pixel(x, y, Rgba([16, 20, 30, 255]));
                }
            }
            // Crisp white text strokes inside each dark banner
            for x in ((rx + 24)..(rx + rw - 24)).step_by(4) {
                for dy in 10..24 {
                    modal.put_pixel(x, ry + dy, Rgba([242, 236, 210, 255]));
                }
            }
        }
        assert!(detect_augment_modal_cv(&modal, &cal));
    }

    #[test]
    fn colorblind_hp_gold_prismatic_modal_sidebar_and_advanced_identity_paths_work() {
        let cat = TftCatalog::load_bundled().expect("catalog");
        let cal = HudCalibration::default();

        // Colorblind yellow/gold framed HP bar (must pass) vs small unframed gold star pixels (must not fake HP)
        let mut cb_crop = RgbaImage::from_pixel(84, 54, Rgba([18, 24, 34, 255]));
        for x in 14..66 {
            cb_crop.put_pixel(x, 22, Rgba([16, 20, 26, 255]));
            cb_crop.put_pixel(x, 23, Rgba([232, 204, 48, 255]));
            cb_crop.put_pixel(x, 24, Rgba([224, 196, 44, 255]));
            cb_crop.put_pixel(x, 25, Rgba([16, 20, 26, 255]));
        }
        assert_eq!(detect_slot_unit(&cb_crop), Some(1));

        // Gold augment modal cards (brighter metallic bg ~130 luma)
        let mut gold_modal = RgbaImage::from_pixel(1920, 1080, Rgba([22, 48, 34, 255]));
        for rect in cal.augment_slots {
            let (rx, ry, rw, rh) = rect.to_pixel_rect(1920, 1080).unwrap();
            for y in ry..ry + rh {
                for x in rx..rx + rw {
                    gold_modal.put_pixel(x, y, Rgba([168, 128, 42, 255]));
                }
            }
            for x in ((rx + 24)..(rx + rw - 24)).step_by(4) {
                for dy in 10..24 {
                    gold_modal.put_pixel(x, ry + dy, Rgba([252, 248, 235, 255]));
                }
            }
        }
        assert!(detect_augment_modal_cv(&gold_modal, &cal));

        // Sidebar filters condensed VN stat labels (`nangluong`, `tocdanh`) and accepts HP > 100
        let sidebar = "Nang Luong 80\nTinyTitansPlayer 125\nToc Danh 90\n";
        let players = parse_lobby_sidebar_text(sidebar, &cat);
        assert_eq!(players, vec![("TinyTitansPlayer".to_string(), Some(125))]);

        // Auto-upgrade 1★ -> 2★ on 3rd copy purchase + preserve_board_on_transition prevents combat wipe
        let ahri = cat.match_champion("Ahri").unwrap().champion;
        let mut prev_shop = empty_shop();
        prev_shop[0].matched_champion = Some(ahri.name.clone());
        prev_shop[0].matched_api_name = Some(ahri.id.clone());
        prev_shop[0].cost = Some(ahri.cost);
        let curr_shop = empty_shop();

        let prev_board = BoardState {
            occupied_hexes: vec![OccupiedSlot::cv(4, 1)],
            bench_slots: vec![],
            ..Default::default()
        };
        let upgraded = build_board_state_with_identity(
            vec![OccupiedSlot::cv(4, 2)],
            vec![],
            "",
            "",
            &BoardIdentityContext {
                prev_board: Some(&prev_board),
                prev_shop: &prev_shop,
                curr_shop: &curr_shop,
                prev_gold: Some(40),
                curr_gold: Some(40 - ahri.cost),
                cursor: CursorSlotContext::default(),
                same_round: true,
                preserve_board_on_transition: true,
            },
            &cat,
        );
        assert_eq!(
            upgraded.occupied_hexes[0].unit.as_ref().map(|u| (u.name.as_str(), u.source)),
            Some(("Ahri", HexIdentitySource::ShopBuyTrack))
        );

        let preserved = build_board_state_with_identity(
            vec![],
            vec![],
            "",
            "",
            &BoardIdentityContext {
                prev_board: Some(&upgraded),
                prev_shop: &curr_shop,
                curr_shop: &curr_shop,
                prev_gold: Some(36),
                curr_gold: Some(41),
                cursor: CursorSlotContext::default(),
                same_round: false,
                preserve_board_on_transition: true,
            },
            &cat,
        );
        assert_eq!(preserved.occupied_hexes.len(), 1);
        assert_eq!(preserved.occupied_hexes[0].unit.as_ref().unwrap().name, "Ahri");
    }

    #[test]
    fn real_ocr_multiline_sidebar_traits_and_100hp_tick_hp_bars_work() {
        let cat = TftCatalog::load_bundled().expect("catalog");

        // Tank HP bar divided every 12px by a 2px black 100-HP divider tick
        let mut tank = RgbaImage::from_pixel(86, 58, Rgba([18, 24, 34, 255]));
        for x in 12..72 {
            tank.put_pixel(x, 20, Rgba([15, 20, 28, 255]));
            let is_tick = (x - 12) % 12 >= 10;
            let c = if is_tick { Rgba([15, 20, 28, 255]) } else { Rgba([52, 210, 112, 255]) };
            tank.put_pixel(x, 21, c);
            tank.put_pixel(x, 22, c);
            tank.put_pixel(x, 23, Rgba([15, 20, 28, 255]));
        }
        assert_eq!(detect_slot_unit(&tank), Some(1));

        // Two-line stacked PP-OCRv5 sidebar + 'o' eliminated 0 HP, and damage meter guard
        let stacked = "theeogm\n100\nTheLegalDamage\no\n";
        let players = parse_lobby_sidebar_text(stacked, &cat);
        assert_eq!(
            players,
            vec![
                ("theeogm".to_string(), Some(100)),
                ("TheLegalDamage".to_string(), Some(0)),
            ]
        );
        let dmg_panel = "48\nhotopp\nDamage\nDealt\n883\n742\n";
        assert!(parse_lobby_sidebar_text(dmg_panel, &cat).is_empty());

        // Multi-line PP-OCRv5 trait pairs including corrupted '|/2' = 1/2 count and '>' ladder ignore
        let stacked_traits = "K/DA\n4\nBiên Đạo\n|/2\nPháp Sư\n2 > 4 > 6\n";
        let traits = parse_trait_panel_text(stacked_traits, &cat);
        let mapped: Vec<_> = traits.iter().map(|t| (t.name.as_str(), t.count)).collect();
        assert!(mapped.contains(&("K/DA", Some(4))));
        assert!(mapped.contains(&("Biên Đạo", Some(1))));
        assert!(mapped.contains(&("Pháp Sư", None)));
    }
}
