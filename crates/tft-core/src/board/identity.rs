use crate::data::TftCatalog;
use crate::types::{
    BoardState, ChampionInfo, HexIdentitySource, HudCalibration, InspectedUnit, ObservedTrait,
    OccupiedSlot, ShopSlotState, SlotIdentity,
};
use image::RgbaImage;
use std::collections::{BTreeMap, BTreeSet};

/// Pluggable visual classifier hook for per-hex 3D/icon recognition (Milestone 4 ONNX / template matcher).
pub trait HexVisualClassifier: Send + Sync {
    fn classify_hex(&self, crop: &RgbaImage, stars: u8) -> Option<SlotIdentity>;
}

/// Passive cursor location inside the TFT client window (`[0.0, 1.0]`), resolved to hex/bench index.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CursorSlotContext {
    pub hovered_hex: Option<u8>,
    pub hovered_bench: Option<u8>,
}

/// Multi-signal context used to bind champion identities to individual board hexes & bench slots
/// without reading game memory (Vanguard-safe).
#[derive(Debug, Clone, Default)]
pub struct BoardIdentityContext<'a> {
    pub prev_board: Option<&'a BoardState>,
    pub prev_shop: &'a [ShopSlotState],
    pub curr_shop: &'a [ShopSlotState],
    pub prev_gold: Option<u8>,
    pub curr_gold: Option<u8>,
    pub cursor: CursorSlotContext,
    pub same_round: bool,
    pub preserve_board_on_transition: bool,
}

/// Map normalized `(x, y)` cursor position inside TFT client rect to a board hex or bench slot.
/// Expands the search box slightly downward because a unit's clickable 3D hitbox sits directly
/// below its floating HP bar (`board_hexes` / `bench_slots`).
pub fn resolve_cursor_slot(
    cursor_norm: Option<(f32, f32)>,
    cal: &HudCalibration,
) -> CursorSlotContext {
    let Some((cx, cy)) = cursor_norm else {
        return CursorSlotContext::default();
    };
    if !(0.0..=1.0).contains(&cx) || !(0.0..=1.0).contains(&cy) {
        return CursorSlotContext::default();
    }
    for (idx, rect) in cal.board_hexes.iter().enumerate() {
        let Some(adj) = rect.adjusted(cal) else {
            continue;
        };
        let x0 = (adj.x - 0.008).max(0.0);
        let x1 = (adj.x + adj.w + 0.008).min(1.0);
        let y0 = adj.y;
        let y1 = (adj.y + adj.h + 0.045).min(1.0);
        if cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1 {
            return CursorSlotContext {
                hovered_hex: Some(idx as u8),
                hovered_bench: None,
            };
        }
    }
    for (idx, rect) in cal.bench_slots.iter().enumerate() {
        let Some(adj) = rect.adjusted(cal) else {
            continue;
        };
        let x0 = (adj.x - 0.006).max(0.0);
        let x1 = (adj.x + adj.w + 0.006).min(1.0);
        let y0 = adj.y;
        let y1 = (adj.y + adj.h + 0.04).min(1.0);
        if cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1 {
            return CursorSlotContext {
                hovered_hex: None,
                hovered_bench: Some(idx as u8),
            };
        }
    }
    CursorSlotContext::default()
}

fn identity_from_champion(
    ch: &ChampionInfo,
    source: HexIdentitySource,
    confidence: f32,
) -> SlotIdentity {
    SlotIdentity {
        api_name: ch.id.clone(),
        name: ch.name.clone(),
        icon_url: ch.icon_url.clone(),
        cost: ch.cost,
        source,
        confidence,
    }
}

fn identity_from_inspected(unit: &InspectedUnit, source: HexIdentitySource, confidence: f32) -> SlotIdentity {
    SlotIdentity {
        api_name: unit.api_name.clone(),
        name: unit.name.clone(),
        icon_url: unit.icon_url.clone(),
        cost: unit.cost,
        source,
        confidence,
    }
}

/// Fuse all Vanguard-safe identity signals onto the current `occupied_hexes` and `bench_slots`:
/// 1. Carry forward verified slot identities on persisting occupied slots.
/// 2. Track single-unit drag/move transitions between board/bench slots.
/// 3. Bind newly purchased shop cards when a shop slot disappears and gold drops by unit cost.
/// 4. Bind right-clicked `inspected_unit` directly to the hex/bench slot under the cursor.
/// 5. Narrow & bind the last unknown board hex using `observed_traits` counts.
pub fn reconcile_slot_identities(
    hexes: &mut [OccupiedSlot],
    bench: &mut [OccupiedSlot],
    observed_traits: &[ObservedTrait],
    inspected_unit: Option<&InspectedUnit>,
    ctx: &BoardIdentityContext<'_>,
    catalog: &TftCatalog,
) {
    // 1. Preserve identities on slots that stayed occupied across frames.
    let mut prev_hex_map: BTreeMap<u8, (u8, Option<SlotIdentity>)> = BTreeMap::new();
    let mut prev_bench_map: BTreeMap<u8, (u8, Option<SlotIdentity>)> = BTreeMap::new();
    if let Some(prev) = ctx.prev_board {
        for s in &prev.occupied_hexes {
            prev_hex_map.insert(s.index, (s.stars, s.unit.clone()));
        }
        for s in &prev.bench_slots {
            prev_bench_map.insert(s.index, (s.stars, s.unit.clone()));
        }
    }

    for slot in hexes.iter_mut() {
        if slot.unit.is_none() {
            if let Some((_, Some(prev_id))) = prev_hex_map.get(&slot.index) {
                slot.unit = Some(prev_id.clone());
            }
        }
    }
    for slot in bench.iter_mut() {
        if slot.unit.is_none() {
            if let Some((_, Some(prev_id))) = prev_bench_map.get(&slot.index) {
                slot.unit = Some(prev_id.clone());
            }
        }
    }

    // 2. Drag / Move tracker: exactly 1 identified slot vacated and 1 unidentified slot appeared.
    reconcile_single_slot_move(hexes, bench, &prev_hex_map, &prev_bench_map);

    // 3. Shop-Buy tracker: 1 shop card bought (slot cleared + gold dropped by cost) -> newly appeared 1★ slot.
    reconcile_shop_purchase(hexes, bench, &prev_hex_map, &prev_bench_map, ctx, catalog);

    // 4. Cursor-to-Hex Inspect binder: direct high-confidence binding when user right-clicks a unit.
    if let Some(unit) = inspected_unit {
        if let Some(hex_idx) = ctx.cursor.hovered_hex {
            if let Some(slot) = hexes.iter_mut().find(|s| s.index == hex_idx) {
                slot.unit = Some(identity_from_inspected(unit, HexIdentitySource::CursorInspect, 0.95));
            }
        } else if let Some(bench_idx) = ctx.cursor.hovered_bench {
            if let Some(slot) = bench.iter_mut().find(|s| s.index == bench_idx) {
                slot.unit = Some(identity_from_inspected(unit, HexIdentitySource::CursorInspect, 0.95));
            }
        }
    }

    // 5. Trait Constraint Solver: infer remaining single unknown board hex from active trait counts.
    solve_remaining_by_traits(hexes, observed_traits, catalog);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotZone {
    Board(usize),
    Bench(usize),
}

fn reconcile_single_slot_move(
    hexes: &mut [OccupiedSlot],
    bench: &mut [OccupiedSlot],
    prev_hex_map: &BTreeMap<u8, (u8, Option<SlotIdentity>)>,
    prev_bench_map: &BTreeMap<u8, (u8, Option<SlotIdentity>)>,
) {
    let curr_hex_indices: BTreeSet<u8> = hexes.iter().map(|s| s.index).collect();
    let curr_bench_indices: BTreeSet<u8> = bench.iter().map(|s| s.index).collect();

    let mut vacated: Vec<(u8, SlotIdentity)> = Vec::new();
    for (&idx, (stars, unit)) in prev_hex_map {
        if !curr_hex_indices.contains(&idx) {
            if let Some(id) = unit {
                vacated.push((*stars, id.clone()));
            }
        }
    }
    for (&idx, (stars, unit)) in prev_bench_map {
        if !curr_bench_indices.contains(&idx) {
            if let Some(id) = unit {
                vacated.push((*stars, id.clone()));
            }
        }
    }

    let mut appeared: Vec<(SlotZone, u8)> = Vec::new();
    for (pos, slot) in hexes.iter().enumerate() {
        if slot.unit.is_none() && !prev_hex_map.contains_key(&slot.index) {
            appeared.push((SlotZone::Board(pos), slot.stars));
        }
    }
    for (pos, slot) in bench.iter().enumerate() {
        if slot.unit.is_none() && !prev_bench_map.contains_key(&slot.index) {
            appeared.push((SlotZone::Bench(pos), slot.stars));
        }
    }

    if vacated.len() == 1 && appeared.len() == 1 {
        let (src_stars, mut moved_id) = vacated.remove(0);
        let (dst_zone, dst_stars) = appeared[0];
        if src_stars == dst_stars {
            moved_id.source = HexIdentitySource::DragMoveTrack;
            moved_id.confidence = (moved_id.confidence * 0.92).clamp(0.5, 0.9);
            match dst_zone {
                SlotZone::Board(i) => hexes[i].unit = Some(moved_id),
                SlotZone::Bench(i) => bench[i].unit = Some(moved_id),
            }
        }
    }
}

fn reconcile_shop_purchase(
    hexes: &mut [OccupiedSlot],
    bench: &mut [OccupiedSlot],
    prev_hex_map: &BTreeMap<u8, (u8, Option<SlotIdentity>)>,
    prev_bench_map: &BTreeMap<u8, (u8, Option<SlotIdentity>)>,
    ctx: &BoardIdentityContext<'_>,
    catalog: &TftCatalog,
) {
    if ctx.prev_shop.len() != 5 || ctx.curr_shop.len() != 5 {
        return;
    }

    let mut cleared_champs: Vec<&ChampionInfo> = Vec::new();
    let mut unchanged_shop_slots = 0usize;
    for i in 0..5 {
        let prev_api = ctx.prev_shop[i].matched_api_name.as_deref();
        let curr_api = ctx.curr_shop[i].matched_api_name.as_deref();
        if let Some(p_api) = prev_api {
            let curr_empty = curr_api.is_none() && ctx.curr_shop[i].raw_text.trim().is_empty();
            if curr_empty {
                if let Some(ch) = catalog
                    .dataset
                    .champions
                    .iter()
                    .find(|c| c.id.eq_ignore_ascii_case(p_api))
                {
                    cleared_champs.push(ch);
                }
            } else if curr_api.is_some_and(|c_api| c_api.eq_ignore_ascii_case(p_api)) {
                unchanged_shop_slots += 1;
            }
        }
    }
    if cleared_champs.is_empty() {
        return;
    }

    let mut new_bench: Vec<usize> = bench
        .iter()
        .enumerate()
        .filter(|(_, s)| s.unit.is_none() && s.stars == 1 && !prev_bench_map.contains_key(&s.index))
        .map(|(i, _)| i)
        .collect();
    let new_board: Vec<usize> = hexes
        .iter()
        .enumerate()
        .filter(|(_, s)| s.unit.is_none() && s.stars == 1 && !prev_hex_map.contains_key(&s.index))
        .map(|(i, _)| i)
        .collect();

    if let (Some(prev_g), Some(curr_g)) = (ctx.prev_gold, ctx.curr_gold) {
        if prev_g > curr_g {
            let gold_drop = prev_g - curr_g;
            let exact_cost: Vec<&ChampionInfo> = cleared_champs
                .iter()
                .copied()
                .filter(|c| c.cost == gold_drop)
                .collect();
            if exact_cost.len() == 1 {
                let bought = exact_cost[0];
                if new_bench.len() == 1 {
                    bench[new_bench[0]].unit = Some(identity_from_champion(bought, HexIdentitySource::ShopBuyTrack, 0.85));
                    return;
                }
                if new_board.len() == 1 {
                    hexes[new_board[0]].unit = Some(identity_from_champion(bought, HexIdentitySource::ShopBuyTrack, 0.82));
                    return;
                }
                // 3rd copy purchase triggers auto-upgrade on an existing board or bench slot.
                let upgraded_board: Vec<usize> = hexes
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| prev_hex_map.get(&s.index).is_some_and(|(ps, _)| s.stars > *ps))
                    .map(|(i, _)| i)
                    .collect();
                let upgraded_bench: Vec<usize> = bench
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| prev_bench_map.get(&s.index).is_some_and(|(ps, _)| s.stars > *ps))
                    .map(|(i, _)| i)
                    .collect();
                if upgraded_board.len() + upgraded_bench.len() == 1 {
                    if let Some(&pos) = upgraded_board.first() {
                        hexes[pos].unit = Some(identity_from_champion(bought, HexIdentitySource::ShopBuyTrack, 0.86));
                        return;
                    }
                    if let Some(&pos) = upgraded_bench.first() {
                        bench[pos].unit = Some(identity_from_champion(bought, HexIdentitySource::ShopBuyTrack, 0.86));
                        return;
                    }
                }
            }

            // Same-champion double-buy in one tick (e.g. clicking 2 copies of the same unit rapidly).
            if cleared_champs.len() == 2
                && cleared_champs[0].id.eq_ignore_ascii_case(&cleared_champs[1].id)
                && gold_drop == cleared_champs[0].cost.saturating_mul(2)
                && new_bench.len() == 2
            {
                let bought = cleared_champs[0];
                for idx in new_bench.drain(..) {
                    bench[idx].unit = Some(identity_from_champion(bought, HexIdentitySource::ShopBuyTrack, 0.84));
                }
                return;
            }
        }
    }

    // Round-income simultaneous purchase: exactly 1 card left the shop while other shop cards
    // stayed identical (so the shop was not rerolled), and 1 new 1★ bench slot appeared.
    if cleared_champs.len() == 1 && unchanged_shop_slots >= 1 && new_bench.len() == 1 {
        bench[new_bench[0]].unit = Some(identity_from_champion(
            cleared_champs[0],
            HexIdentitySource::ShopBuyTrack,
            0.78,
        ));
    }
}

/// If exactly 1 occupied board hex is still unknown and `observed_traits` shows unmet trait counts
/// beyond the already-identified unique champions on board, narrow candidates in the Set 19 catalog.
/// Rejects candidates carrying traits already at saturation, and binds only when 1 champion matches.
fn solve_remaining_by_traits(
    hexes: &mut [OccupiedSlot],
    observed_traits: &[ObservedTrait],
    catalog: &TftCatalog,
) {
    let unknown_positions: Vec<usize> = hexes
        .iter()
        .enumerate()
        .filter(|(_, s)| s.unit.is_none())
        .map(|(i, _)| i)
        .collect();
    if unknown_positions.len() != 1 || observed_traits.is_empty() {
        return;
    }

    // Count trait contributions from already-identified distinct champions on the board.
    let mut known_apis: BTreeSet<String> = BTreeSet::new();
    let mut known_trait_counts: BTreeMap<&str, u8> = BTreeMap::new();
    for slot in hexes.iter() {
        if let Some(ref id) = slot.unit {
            if known_apis.insert(id.api_name.to_ascii_lowercase()) {
                if let Some(ch) = catalog
                    .dataset
                    .champions
                    .iter()
                    .find(|c| c.id.eq_ignore_ascii_case(&id.api_name))
                {
                    for tr in &ch.traits {
                        *known_trait_counts.entry(tr.as_str()).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    let mut required_traits: Vec<&str> = Vec::new();
    let mut saturated_traits: Vec<&str> = Vec::new();
    for tr in observed_traits {
        let Some(obs) = tr.count else { continue };
        let already = known_trait_counts.get(tr.name.as_str()).copied().unwrap_or(0);
        if obs > already {
            required_traits.push(tr.name.as_str());
        } else {
            saturated_traits.push(tr.name.as_str());
        }
    }
    if required_traits.is_empty() {
        return;
    }

    let matches: Vec<&ChampionInfo> = catalog
        .dataset
        .champions
        .iter()
        .filter(|ch| !known_apis.contains(&ch.id.to_ascii_lowercase()))
        .filter(|ch| {
            required_traits
                .iter()
                .all(|req| ch.traits.iter().any(|ct| ct == req))
                && !saturated_traits
                    .iter()
                    .any(|sat| ch.traits.iter().any(|ct| ct == sat))
        })
        .collect();

    if matches.len() == 1 {
        hexes[unknown_positions[0]].unit = Some(identity_from_champion(
            matches[0],
            HexIdentitySource::TraitSolver,
            0.78,
        ));
    }
}
