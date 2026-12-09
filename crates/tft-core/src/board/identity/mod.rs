use crate::board::cv::visual_hash_distance;
use crate::calibration::ResolvedLayout;
use crate::data::TftCatalog;
use crate::observation::{BoardOwner, BoardScanStatus};
use crate::types::{
    BoardState, ChampionInfo, HexIdentitySource, HudCalibration, InspectedUnit, ObservedTrait,
    OccupiedSlot, ShopSlotState, SlotIdentity,
};
use image::RgbaImage;
use std::collections::{BTreeMap, BTreeSet};

mod reconcile;

use reconcile::{
    reconcile_shop_purchase, reconcile_single_slot_move, reconcile_two_slot_swap,
    solve_remaining_by_traits,
};

const VISUAL_MISMATCH_THRESHOLD: u32 = 16;
const VISUAL_MATCH_THRESHOLD: u32 = 10;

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
    pub board_scan_status: BoardScanStatus,
    pub board_owner: BoardOwner,
    pub unit_inspect_text: Option<&'a str>,
}

/// Map normalized `(x, y)` cursor position inside TFT client rect to a board hex or bench slot
/// using the unified `ResolvedLayout` (height-anchored across 4:3, 16:10, 16:9, 21:9).
pub fn resolve_cursor_slot_in_layout(
    cursor_norm: Option<(f32, f32)>,
    layout: &ResolvedLayout,
) -> CursorSlotContext {
    let Some((cx, cy)) = cursor_norm else {
        return CursorSlotContext::default();
    };
    if !(0.0..=1.0).contains(&cx) || !(0.0..=1.0).contains(&cy) {
        return CursorSlotContext::default();
    }
    for (idx, rect) in layout.board_hexes.iter().enumerate() {
        let x0 = (rect.x - 0.008).max(0.0);
        let x1 = (rect.x + rect.w + 0.008).min(1.0);
        let y0 = rect.y;
        let y1 = (rect.y + rect.h + 0.045).min(1.0);
        if cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1 {
            return CursorSlotContext {
                hovered_hex: Some(idx as u8),
                hovered_bench: None,
            };
        }
    }
    for (idx, rect) in layout.bench_slots.iter().enumerate() {
        let x0 = (rect.x - 0.006).max(0.0);
        let x1 = (rect.x + rect.w + 0.006).min(1.0);
        let y0 = rect.y;
        let y1 = (rect.y + rect.h + 0.04).min(1.0);
        if cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1 {
            return CursorSlotContext {
                hovered_hex: None,
                hovered_bench: Some(idx as u8),
            };
        }
    }
    CursorSlotContext::default()
}

/// Map normalized `(x, y)` cursor position inside TFT client rect to a board hex or bench slot.
pub fn resolve_cursor_slot(
    cursor_norm: Option<(f32, f32)>,
    cal: &HudCalibration,
) -> CursorSlotContext {
    let Some(layout) = ResolvedLayout::from_prior((1920, 1080), cal) else {
        return CursorSlotContext::default();
    };
    resolve_cursor_slot_in_layout(cursor_norm, &layout)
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

fn identity_from_inspected(
    unit: &InspectedUnit,
    source: HexIdentitySource,
    confidence: f32,
) -> SlotIdentity {
    SlotIdentity {
        api_name: unit.api_name.clone(),
        name: unit.name.clone(),
        icon_url: unit.icon_url.clone(),
        cost: unit.cost,
        source,
        confidence,
    }
}

type PrevSlotEntry = (u8, Option<u64>, Option<SlotIdentity>);

fn should_carry_forward(curr: &OccupiedSlot, prev_stars: u8, prev_hash: Option<u64>) -> bool {
    if curr.stars < prev_stars {
        return false;
    }
    if let (Some(ph), Some(ch)) = (prev_hash, curr.visual_hash) {
        if visual_hash_distance(ph, ch) >= VISUAL_MISMATCH_THRESHOLD {
            return false;
        }
    }
    true
}

/// Fuse all Vanguard-safe identity signals onto the current `occupied_hexes` and `bench_slots`:
/// 1. Carry forward verified slot identities on persisting occupied slots (guarded by star & visual hash).
/// 2. Detect two-unit swaps between two already-occupied slots via visual fingerprints.
/// 3. Track single-unit drag/move transitions between board/bench slots.
/// 4. Bind newly purchased shop cards when a shop slot disappears and gold drops by unit cost.
/// 5. Bind right-clicked `inspected_unit` directly to the hex/bench slot under the cursor.
/// 6. Narrow & bind the last unknown board hex using `observed_traits` counts.
pub fn reconcile_slot_identities(
    hexes: &mut [OccupiedSlot],
    bench: &mut [OccupiedSlot],
    observed_traits: &[ObservedTrait],
    inspected_unit: Option<&InspectedUnit>,
    ctx: &BoardIdentityContext<'_>,
    catalog: &TftCatalog,
) {
    // 1. Preserve identities on slots that stayed visually consistent across frames.
    let mut prev_hex_map: BTreeMap<u8, PrevSlotEntry> = BTreeMap::new();
    let mut prev_bench_map: BTreeMap<u8, PrevSlotEntry> = BTreeMap::new();
    if let Some(prev) = ctx.prev_board {
        for s in &prev.occupied_hexes {
            prev_hex_map.insert(s.index, (s.stars, s.visual_hash, s.unit.clone()));
        }
        for s in &prev.bench_slots {
            prev_bench_map.insert(s.index, (s.stars, s.visual_hash, s.unit.clone()));
        }
    }

    for slot in hexes.iter_mut() {
        if slot.unit.is_none() {
            if let Some(&(prev_stars, prev_hash, Some(ref prev_id))) = prev_hex_map.get(&slot.index)
            {
                if should_carry_forward(slot, prev_stars, prev_hash) {
                    slot.unit = Some(prev_id.clone());
                }
            }
        }
    }
    for slot in bench.iter_mut() {
        if slot.unit.is_none() {
            if let Some(&(prev_stars, prev_hash, Some(ref prev_id))) =
                prev_bench_map.get(&slot.index)
            {
                if should_carry_forward(slot, prev_stars, prev_hash) {
                    slot.unit = Some(prev_id.clone());
                }
            }
        }
    }

    // 2. Two-slot swap tracker: two occupied slots both dropped identity due to visual mismatch
    // and each new crop visually matches the other's previous crop.
    reconcile_two_slot_swap(hexes, bench, &prev_hex_map, &prev_bench_map);

    // 3. Drag / Move tracker: exactly 1 identified slot vacated and 1 unidentified slot appeared.
    reconcile_single_slot_move(hexes, bench, &prev_hex_map, &prev_bench_map);

    // 4. Shop-Buy tracker: 1 shop card bought (slot cleared + gold dropped by cost) -> newly appeared 1★ slot.
    reconcile_shop_purchase(hexes, bench, &prev_hex_map, &prev_bench_map, ctx, catalog);

    // 5. Cursor-to-Hex Inspect binder: direct high-confidence binding when user right-clicks a unit.
    if let Some(unit) = inspected_unit {
        if let Some(hex_idx) = ctx.cursor.hovered_hex {
            if let Some(slot) = hexes.iter_mut().find(|s| s.index == hex_idx) {
                slot.unit = Some(identity_from_inspected(
                    unit,
                    HexIdentitySource::CursorInspect,
                    0.95,
                ));
            }
        } else if let Some(bench_idx) = ctx.cursor.hovered_bench {
            if let Some(slot) = bench.iter_mut().find(|s| s.index == bench_idx) {
                slot.unit = Some(identity_from_inspected(
                    unit,
                    HexIdentitySource::CursorInspect,
                    0.95,
                ));
            }
        }
    }

    // 6. Trait Constraint Solver: infer remaining single unknown board hex from active trait counts.
    solve_remaining_by_traits(hexes, observed_traits, catalog);
}
