use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotZone {
    Board(usize),
    Bench(usize),
}

pub(super) fn reconcile_two_slot_swap(
    hexes: &mut [OccupiedSlot],
    bench: &mut [OccupiedSlot],
    prev_hex_map: &BTreeMap<u8, PrevSlotEntry>,
    prev_bench_map: &BTreeMap<u8, PrevSlotEntry>,
) {
    let mut swapped_candidates: Vec<(SlotZone, u8, u64, u64, SlotIdentity)> = Vec::new();
    for (pos, slot) in hexes.iter().enumerate() {
        if slot.unit.is_none() {
            if let (Some(curr_h), Some(&(ps, Some(prev_h), Some(ref prev_id)))) =
                (slot.visual_hash, prev_hex_map.get(&slot.index))
            {
                if slot.stars == ps
                    && visual_hash_distance(prev_h, curr_h) >= VISUAL_MISMATCH_THRESHOLD
                {
                    swapped_candidates.push((
                        SlotZone::Board(pos),
                        slot.stars,
                        prev_h,
                        curr_h,
                        prev_id.clone(),
                    ));
                }
            }
        }
    }
    for (pos, slot) in bench.iter().enumerate() {
        if slot.unit.is_none() {
            if let (Some(curr_h), Some(&(ps, Some(prev_h), Some(ref prev_id)))) =
                (slot.visual_hash, prev_bench_map.get(&slot.index))
            {
                if slot.stars == ps
                    && visual_hash_distance(prev_h, curr_h) >= VISUAL_MISMATCH_THRESHOLD
                {
                    swapped_candidates.push((
                        SlotZone::Bench(pos),
                        slot.stars,
                        prev_h,
                        curr_h,
                        prev_id.clone(),
                    ));
                }
            }
        }
    }

    if swapped_candidates.len() != 2 {
        return;
    }
    let (zone_a, stars_a, prev_ha, curr_ha, mut id_a) = swapped_candidates.remove(0);
    let (zone_b, stars_b, prev_hb, curr_hb, mut id_b) = swapped_candidates.remove(0);
    if stars_a != stars_b {
        return;
    }
    if visual_hash_distance(curr_ha, prev_hb) <= VISUAL_MATCH_THRESHOLD
        && visual_hash_distance(curr_hb, prev_ha) <= VISUAL_MATCH_THRESHOLD
    {
        id_a.source = HexIdentitySource::DragMoveTrack;
        id_a.confidence = (id_a.confidence * 0.90).clamp(0.5, 0.9);
        id_b.source = HexIdentitySource::DragMoveTrack;
        id_b.confidence = (id_b.confidence * 0.90).clamp(0.5, 0.9);
        match zone_a {
            SlotZone::Board(i) => hexes[i].unit = Some(id_b),
            SlotZone::Bench(i) => bench[i].unit = Some(id_b),
        }
        match zone_b {
            SlotZone::Board(i) => hexes[i].unit = Some(id_a),
            SlotZone::Bench(i) => bench[i].unit = Some(id_a),
        }
    }
}

pub(super) fn reconcile_single_slot_move(
    hexes: &mut [OccupiedSlot],
    bench: &mut [OccupiedSlot],
    prev_hex_map: &BTreeMap<u8, PrevSlotEntry>,
    prev_bench_map: &BTreeMap<u8, PrevSlotEntry>,
) {
    let curr_hex_indices: BTreeSet<u8> = hexes.iter().map(|s| s.index).collect();
    let curr_bench_indices: BTreeSet<u8> = bench.iter().map(|s| s.index).collect();

    let mut vacated: Vec<(u8, SlotIdentity)> = Vec::new();
    for (&idx, (stars, _, unit)) in prev_hex_map {
        if !curr_hex_indices.contains(&idx) {
            if let Some(id) = unit {
                vacated.push((*stars, id.clone()));
            }
        }
    }
    for (&idx, (stars, _, unit)) in prev_bench_map {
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

pub(super) fn reconcile_shop_purchase(
    hexes: &mut [OccupiedSlot],
    bench: &mut [OccupiedSlot],
    prev_hex_map: &BTreeMap<u8, PrevSlotEntry>,
    prev_bench_map: &BTreeMap<u8, PrevSlotEntry>,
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
                    bench[new_bench[0]].unit = Some(identity_from_champion(
                        bought,
                        HexIdentitySource::ShopBuyTrack,
                        0.85,
                    ));
                    return;
                }
                if new_board.len() == 1 {
                    hexes[new_board[0]].unit = Some(identity_from_champion(
                        bought,
                        HexIdentitySource::ShopBuyTrack,
                        0.82,
                    ));
                    return;
                }
                // 3rd copy purchase triggers auto-upgrade on an existing board or bench slot.
                let upgraded_board: Vec<usize> = hexes
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        prev_hex_map
                            .get(&s.index)
                            .is_some_and(|(ps, _, _)| s.stars > *ps)
                    })
                    .map(|(i, _)| i)
                    .collect();
                let upgraded_bench: Vec<usize> = bench
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        prev_bench_map
                            .get(&s.index)
                            .is_some_and(|(ps, _, _)| s.stars > *ps)
                    })
                    .map(|(i, _)| i)
                    .collect();
                if upgraded_board.len() + upgraded_bench.len() == 1 {
                    if let Some(&pos) = upgraded_board.first() {
                        hexes[pos].unit = Some(identity_from_champion(
                            bought,
                            HexIdentitySource::ShopBuyTrack,
                            0.86,
                        ));
                        return;
                    }
                    if let Some(&pos) = upgraded_bench.first() {
                        bench[pos].unit = Some(identity_from_champion(
                            bought,
                            HexIdentitySource::ShopBuyTrack,
                            0.86,
                        ));
                        return;
                    }
                }
            }

            // Same-champion double-buy in one tick (e.g. clicking 2 copies of the same unit rapidly).
            if cleared_champs.len() == 2
                && cleared_champs[0]
                    .id
                    .eq_ignore_ascii_case(&cleared_champs[1].id)
                && gold_drop == cleared_champs[0].cost.saturating_mul(2)
                && new_bench.len() == 2
            {
                let bought = cleared_champs[0];
                for idx in new_bench.drain(..) {
                    bench[idx].unit = Some(identity_from_champion(
                        bought,
                        HexIdentitySource::ShopBuyTrack,
                        0.84,
                    ));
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
pub(super) fn solve_remaining_by_traits(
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
        let already = known_trait_counts
            .get(tr.name.as_str())
            .copied()
            .unwrap_or(0);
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
