pub mod cv;
pub mod identity;
pub mod parsers;
pub mod positioning;

pub use cv::{
    BoardCvScan, classify_scene, compute_slot_visual_hash, detect_augment_modal_cv,
    detect_augment_modal_cv_resolved, detect_enemy_hp_bar, detect_item_slot_occupied,
    detect_slot_unit, scan_board_and_bench_cv, scan_board_and_bench_detailed, scan_item_bench_cv,
    scan_item_bench_slots_cv, visual_hash_distance,
};
pub use identity::{
    BoardIdentityContext, CursorSlotContext, HexVisualClassifier, reconcile_slot_identities,
    resolve_cursor_slot, resolve_cursor_slot_in_layout,
};
pub use parsers::{
    parse_inspected_unit, parse_lobby_sidebar_text, parse_observed_items, parse_trait_panel_text,
};
pub use positioning::evaluate_board_positioning;

use crate::data::TftCatalog;
use crate::observation::{BoardOwner, BoardScanStatus};
use crate::types::{BoardState, ChampionCopySummary, InspectedUnit, ObservedItem, OccupiedSlot};
use std::collections::BTreeMap;

/// Aggregate total champion copies across board hexes and bench slots (`1★=1`, `2★=3`, `3★=9`).
pub fn compute_champion_copies(
    hexes: &[OccupiedSlot],
    bench: &[OccupiedSlot],
) -> Vec<ChampionCopySummary> {
    let mut map: BTreeMap<String, ChampionCopySummary> = BTreeMap::new();
    for (is_board, slot) in hexes
        .iter()
        .map(|s| (true, s))
        .chain(bench.iter().map(|s| (false, s)))
    {
        let Some(ref id) = slot.unit else {
            continue;
        };
        let copy_weight = match slot.stars {
            3 => 9u8,
            2 => 3u8,
            _ => 1u8,
        };
        let entry = map
            .entry(id.api_name.to_ascii_lowercase())
            .or_insert_with(|| ChampionCopySummary {
                api_name: id.api_name.clone(),
                name: id.name.clone(),
                icon_url: id.icon_url.clone(),
                cost: id.cost,
                copies: 0,
                board_count: 0,
                bench_count: 0,
                to_next_star: 0,
            });
        entry.copies = entry.copies.saturating_add(copy_weight);
        if is_board {
            entry.board_count = entry.board_count.saturating_add(1);
        } else {
            entry.bench_count = entry.bench_count.saturating_add(1);
        }
    }
    let mut out: Vec<ChampionCopySummary> = map
        .into_values()
        .map(|mut c| {
            c.to_next_star = if c.copies < 3 {
                3 - c.copies
            } else if c.copies < 9 {
                9 - c.copies
            } else {
                0
            };
            c
        })
        .collect();
    out.sort_by(|a, b| {
        b.copies
            .cmp(&a.copies)
            .then_with(|| b.cost.cmp(&a.cost))
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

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

    // SYS-06: When scouting an opponent board, never overwrite self_board with opponent units.
    if ctx.board_owner == BoardOwner::OpponentBoard {
        let mut preserved = prev.cloned().unwrap_or_default();
        preserved.scan_status = BoardScanStatus::ViewingOpponent;
        preserved.owner = BoardOwner::OpponentBoard;
        return preserved;
    }

    let mut occupied_hexes = if !cv_hexes.is_empty() {
        cv_hexes
    } else if ctx.board_scan_status == BoardScanStatus::Occluded
        || ((same_round || ctx.preserve_board_on_transition)
            && ctx.board_scan_status != BoardScanStatus::InvalidLayout)
    {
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

    // SYS-07: Prefer dedicated unit_inspect_panel text when available; fall back to inspect_text for legacy callers.
    let unit_inspect_source = ctx.unit_inspect_text.unwrap_or(inspect_text);
    let inspected_unit = parse_inspected_unit(unit_inspect_source, catalog);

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
    for it in parse_observed_items(unit_inspect_source, catalog) {
        item_map
            .entry(it.id.clone())
            .and_modify(|prev_it| prev_it.count = prev_it.count.max(it.count))
            .or_insert(it);
    }

    let scan_status = if ctx.board_scan_status != BoardScanStatus::Unknown {
        ctx.board_scan_status
    } else if !occupied_hexes.is_empty() || !bench_slots.is_empty() {
        BoardScanStatus::Detected
    } else {
        BoardScanStatus::Unknown
    };
    let owner = if ctx.board_owner != BoardOwner::Unknown {
        ctx.board_owner
    } else {
        BoardOwner::SelfBoard
    };

    let champion_copies = compute_champion_copies(&occupied_hexes, &bench_slots);

    BoardState {
        occupied_hexes,
        bench_slots,
        observed_traits,
        inspected_unit,
        known_units: known_map.into_values().collect(),
        champion_copies,
        item_bench_count: prev
            .filter(|_| same_round)
            .map(|p| p.item_bench_count)
            .unwrap_or(0),
        item_bench_occupied_slots: prev
            .filter(|_| same_round)
            .map(|p| p.item_bench_occupied_slots.clone())
            .unwrap_or_default(),
        observed_items: item_map.into_values().collect(),
        positioning: None,
        scan_status,
        owner,
    }
}
#[cfg(test)]
mod tests;
