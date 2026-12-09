use crate::data::TftCatalog;
use crate::types::{
    BoardPositioningAdvice, BoardState, HexMatchStatus, MetaComp, OccupiedSlot, TargetHexMarker,
};
use std::collections::{BTreeMap, BTreeSet};

/// Compare live occupied board hexes (and per-hex identities when known) against the pinned comp's 7x4 layout.
pub fn evaluate_board_positioning(
    board: &BoardState,
    pinned_comp: &MetaComp,
    catalog: &TftCatalog,
) -> BoardPositioningAdvice {
    let slot_by_index: BTreeMap<u8, &OccupiedSlot> = board
        .occupied_hexes
        .iter()
        .map(|s| (s.index, s))
        .collect();
    let champ_by_api: BTreeMap<String, &crate::types::ChampionInfo> = catalog
        .dataset
        .champions
        .iter()
        .map(|c| (c.id.to_lowercase(), c))
        .collect();

    let mut markers = Vec::new();
    let mut target_set = BTreeSet::new();
    let mut best_missing_carry: Option<(usize, u8, u8, String)> = None;
    let mut wrong_unit_warnings: Vec<(u8, String, String)> = Vec::new();

    for unit in &pinned_comp.core_units {
        let Some(idx) = unit.board_index.filter(|&i| (0..28).contains(&i)) else {
            continue;
        };
        let b_idx = idx as u8;
        if !target_set.insert(b_idx) {
            continue;
        }
        let live_slot = slot_by_index.get(&b_idx).copied();
        let occupied = live_slot.is_some();
        let (match_status, detected_unit_name) = match live_slot {
            None => (HexMatchStatus::Empty, None),
            Some(slot) => match &slot.unit {
                Some(id) if id.api_name.eq_ignore_ascii_case(&unit.api_name) => {
                    (HexMatchStatus::Exact, Some(id.name.clone()))
                }
                Some(id) => {
                    wrong_unit_warnings.push((b_idx, id.name.clone(), unit.name.clone()));
                    (HexMatchStatus::WrongUnit, Some(id.name.clone()))
                }
                None => (HexMatchStatus::OccupiedUnverified, None),
            },
        };

        if (!occupied || match_status == HexMatchStatus::WrongUnit) && !unit.items.is_empty() {
            let cand = (unit.items.len(), unit.cost, b_idx, unit.name.clone());
            if best_missing_carry
                .as_ref()
                .is_none_or(|cur| (cand.0, cand.1) > (cur.0, cur.1))
            {
                best_missing_carry = Some(cand);
            }
        }
        let icon_url = champ_by_api
            .get(&unit.api_name.to_lowercase())
            .map(|c| c.icon_url.clone())
            .unwrap_or_default();
        markers.push(TargetHexMarker {
            board_index: b_idx,
            api_name: unit.api_name.clone(),
            name: unit.name.clone(),
            icon_url,
            cost: unit.cost,
            is_carry: !unit.items.is_empty(),
            occupied,
            match_status,
            detected_unit_name,
        });
    }

    let exact_count = markers
        .iter()
        .filter(|m| m.match_status == HexMatchStatus::Exact)
        .count();
    let matched_count = markers
        .iter()
        .filter(|m| matches!(m.match_status, HexMatchStatus::Exact | HexMatchStatus::OccupiedUnverified))
        .count();
    let target_count = markers.len();
    let misplaced_indices: Vec<u8> = slot_by_index
        .keys()
        .copied()
        .filter(|idx| !target_set.contains(idx))
        .collect();

    let summary = if board.occupied_hexes.is_empty() {
        format!("Bản đồ vị trí bài ghim ({target_count} ô mục tiêu · chưa quét được tướng trên sân)")
    } else if let Some((b_idx, actual, expected)) = wrong_unit_warnings.first() {
        let row = b_idx / 7 + 1;
        let col = b_idx % 7 + 1;
        format!(
            "Sai tướng tại H{row}-Ô{col}: đang là {actual}, bài ghim cần {expected}"
        )
    } else if exact_count == target_count && misplaced_indices.is_empty() {
        format!("Đã xác minh đúng toàn bộ {exact_count}/{target_count} tướng mục tiêu")
    } else if matched_count == target_count && misplaced_indices.is_empty() {
        format!(
            "CV phát hiện tướng ở đủ {matched_count}/{target_count} ô ({exact_count} ô đã xác minh tên)"
        )
    } else if let Some((_, _, b_idx, carry_name)) = best_missing_carry {
        let row = b_idx / 7 + 1;
        let col = b_idx % 7 + 1;
        format!(
            "Có tướng ở {matched_count}/{target_count} ô · Còn trống ô chủ lực {carry_name} (H{row}-Ô{col})"
        )
    } else {
        format!(
            "Có tướng ở {matched_count}/{target_count} ô mục tiêu · {} ô ngoài khung bài ghim",
            misplaced_indices.len()
        )
    };

    BoardPositioningAdvice {
        matched_count,
        target_count,
        misplaced_indices,
        markers,
        summary,
    }
}
