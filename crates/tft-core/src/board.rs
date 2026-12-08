use crate::coords::crop_region;
use crate::data::{TftCatalog, normalize_vi_text};
use crate::types::{
    BoardPositioningAdvice, BoardState, HudCalibration, InspectedUnit, MetaComp, ObservedTrait,
    OccupiedSlot, TargetHexMarker,
};
use image::RgbaImage;
use std::collections::{BTreeMap, BTreeSet};

/// Detect whether an allied unit occupies a board hex or bench slot crop by
/// locating its framed horizontal green/teal HP bar and classifying its star
/// cluster (`1`, `2`, or `3` stars).
pub fn detect_slot_unit(crop: &RgbaImage) -> Option<u8> {
    let w = crop.width();
    let h = crop.height();
    if w < 16 || h < 12 {
        return None;
    }

    let min_run = (w / 5).max(8) as usize;
    let mut hp_bar_row: Option<u32> = None;

    for y in 1..h.saturating_sub(1) {
        let mut run = 0usize;
        let mut max_run = 0usize;
        let mut framed_pixels = 0usize;
        for x in 0..w {
            let px = crop.get_pixel(x, y).0;
            if is_allied_hp_fill(px) {
                run += 1;
                if run > max_run {
                    max_run = run;
                }
                let above = crop.get_pixel(x, y - 1).0;
                let below = crop.get_pixel(x, (y + 1).min(h - 1)).0;
                if is_dark_bar_frame(above) || is_dark_bar_frame(below) {
                    framed_pixels += 1;
                }
            } else {
                run = 0;
            }
        }
        if max_run >= min_run && framed_pixels * 3 >= max_run {
            hp_bar_row = Some(y);
            break;
        }
    }

    let hp_y = hp_bar_row?;
    let y0 = hp_y.saturating_sub(12);
    let y1 = (hp_y + 6).min(h);
    let badge_w = (w * 3 / 5).max(12).min(w);

    let mut gold_px = 0usize;
    let mut silver_px = 0usize;
    let mut min_gold_x = w;
    let mut max_gold_x = 0u32;

    for y in y0..y1 {
        for x in 0..badge_w {
            let [r, g, b, _] = crop.get_pixel(x, y).0;
            if r >= 220 && g >= 170 && b <= 105 && r.saturating_sub(b) >= 115 {
                gold_px += 1;
                min_gold_x = min_gold_x.min(x);
                max_gold_x = max_gold_x.max(x);
            } else if r >= 188 && g >= 192 && b >= 198 && r.abs_diff(b) <= 26 {
                silver_px += 1;
            }
        }
    }

    let scale_area = ((w * h) as usize / 360).max(1);
    let gold_span = max_gold_x.saturating_sub(min_gold_x);
    if gold_px >= 6 * scale_area && gold_span >= (w / 7).max(6) {
        Some(3)
    } else if silver_px >= 5 * scale_area {
        Some(2)
    } else {
        Some(1)
    }
}

fn is_allied_hp_fill([r, g, b, _]: [u8; 4]) -> bool {
    g >= 145 && g > r.saturating_add(30) && g >= b.saturating_sub(16) && r <= 155
}

fn is_dark_bar_frame([r, g, b, _]: [u8; 4]) -> bool {
    r <= 62 && g <= 72 && b <= 82
}

/// Scan all 28 player board hexes and 9 bench slots on a captured client frame.
pub fn scan_board_and_bench_cv(
    frame: &RgbaImage,
    cal: &HudCalibration,
) -> (Vec<OccupiedSlot>, Vec<OccupiedSlot>) {
    if cal.validate().is_err() || frame.width() < 64 || frame.height() < 64 {
        return (Vec::new(), Vec::new());
    }

    let mut hexes = Vec::new();
    for (idx, rect) in cal.board_hexes.iter().copied().enumerate() {
        if let Some(crop) = crop_region(frame, rect, cal) {
            if let Some(stars) = detect_slot_unit(&crop) {
                hexes.push(OccupiedSlot {
                    index: idx as u8,
                    stars,
                });
            }
        }
    }
    // Reject impossible unit counts caused by full-screen arena transition VFX.
    if hexes.len() > 14 {
        hexes.clear();
    }

    let mut bench = Vec::new();
    for (idx, rect) in cal.bench_slots.iter().copied().enumerate() {
        if let Some(crop) = crop_region(frame, rect, cal) {
            if let Some(stars) = detect_slot_unit(&crop) {
                bench.push(OccupiedSlot {
                    index: idx as u8,
                    stars,
                });
            }
        }
    }

    (hexes, bench)
}

/// Parse Vietnamese Trait Tracker OCR text (e.g. `"4 K/DA\n2 Biên Đạo\n3/6 Pháp Sư"`)
/// against known Set 19 traits.
pub fn parse_trait_panel_text(raw: &str, catalog: &TftCatalog) -> Vec<ObservedTrait> {
    if raw.trim().is_empty() {
        return Vec::new();
    }

    let mut traits_by_norm: Vec<(String, &crate::types::TraitInfo)> = catalog
        .dataset
        .traits
        .iter()
        .map(|t| (normalize_vi_text(&t.name), t))
        .filter(|(n, _)| n.len() >= 2)
        .collect();
    // Match longer trait names first so `"True Damage"` wins before substrings.
    traits_by_norm.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    let mut found: BTreeMap<String, ObservedTrait> = BTreeMap::new();
    for segment in raw.split(['\n', '|', '•', ';']) {
        let trimmed = segment.trim();
        if trimmed.is_empty() {
            continue;
        }
        let norm_seg = normalize_vi_text(trimmed);
        if norm_seg.len() < 2 {
            continue;
        }
        let leading_count = extract_trait_count(trimmed);
        for (norm_trait, info) in &traits_by_norm {
            if norm_trait.len() >= 3 && norm_seg.contains(norm_trait.as_str())
                || norm_seg == *norm_trait
            {
                found.entry(info.id.clone()).or_insert_with(|| ObservedTrait {
                    id: info.id.clone(),
                    name: info.name.clone(),
                    icon_url: info.icon_url.clone(),
                    count: leading_count,
                });
            }
        }
    }

    found.into_values().collect()
}

fn extract_trait_count(segment: &str) -> Option<u8> {
    for token in segment.split(|c: char| !c.is_ascii_alphanumeric() && c != '/') {
        if token.is_empty() {
            continue;
        }
        let head = token.split('/').next().unwrap_or(token);
        if let Ok(val) = head.parse::<u8>() {
            if val > 0 {
                return Some(val);
            }
        }
    }
    None
}

pub fn parse_inspected_unit(raw: &str, catalog: &TftCatalog) -> Option<InspectedUnit> {
    let m = catalog.match_champion(raw)?;
    Some(InspectedUnit {
        api_name: m.champion.id,
        name: m.champion.name,
        icon_url: m.champion.icon_url,
        cost: m.champion.cost,
    })
}

/// Merge CV hex/bench presence with Trait Tracker and Unit Inspect OCR.
pub fn build_board_state(
    prev: Option<&BoardState>,
    same_round: bool,
    cv_hexes: Vec<OccupiedSlot>,
    cv_bench: Vec<OccupiedSlot>,
    trait_text: &str,
    inspect_text: &str,
    catalog: &TftCatalog,
) -> BoardState {
    let occupied_hexes = if !cv_hexes.is_empty() {
        cv_hexes
    } else if same_round {
        prev.map(|p| p.occupied_hexes.clone()).unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut observed_traits = parse_trait_panel_text(trait_text, catalog);
    if observed_traits.is_empty() && same_round {
        if let Some(p) = prev {
            observed_traits = p.observed_traits.clone();
        }
    }

    let inspected_unit = parse_inspected_unit(inspect_text, catalog);

    let mut known_map: BTreeMap<String, InspectedUnit> = if same_round {
        prev.map(|p| {
            if occupied_hexes != p.occupied_hexes
                || cv_bench != p.bench_slots
                || !observed_traits.iter().map(|t| (&t.id, t.count))
                    .eq(p.observed_traits.iter().map(|t| (&t.id, t.count)))
            {
                return BTreeMap::new();
            }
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

    BoardState {
        occupied_hexes,
        bench_slots: cv_bench,
        observed_traits,
        inspected_unit,
        known_units: known_map.into_values().collect(),
        positioning: None,
    }
}

/// Compare live occupied board hexes against the pinned comp's target 7x4 layout.
pub fn evaluate_board_positioning(
    board: &BoardState,
    pinned_comp: &MetaComp,
    catalog: &TftCatalog,
) -> BoardPositioningAdvice {
    let occupied_set: BTreeSet<u8> = board.occupied_hexes.iter().map(|s| s.index).collect();
    let champ_by_api: BTreeMap<String, &crate::types::ChampionInfo> = catalog
        .dataset
        .champions
        .iter()
        .map(|c| (c.id.to_lowercase(), c))
        .collect();

    let mut markers = Vec::new();
    let mut target_set = BTreeSet::new();
    let mut best_missing_carry: Option<(usize, u8, u8, String)> = None;
    for unit in &pinned_comp.core_units {
        let Some(idx) = unit.board_index.filter(|&i| (0..28).contains(&i)) else {
            continue;
        };
        let b_idx = idx as u8;
        if !target_set.insert(b_idx) {
            continue;
        }
        let occupied = occupied_set.contains(&b_idx);
        if !occupied && !unit.items.is_empty() {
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
        });
    }

    let matched_count = markers.iter().filter(|m| m.occupied).count();
    let target_count = markers.len();
    let misplaced_indices: Vec<u8> = occupied_set
        .iter()
        .copied()
        .filter(|idx| !target_set.contains(idx))
        .collect();

    let summary = if board.occupied_hexes.is_empty() {
        format!("Bản đồ vị trí bài ghim ({target_count} ô mục tiêu)")
    } else if matched_count == target_count && misplaced_indices.is_empty() {
        format!("Đúng chuẩn {matched_count}/{target_count} ô vị trí đội hình")
    } else if let Some((_, _, b_idx, carry_name)) = best_missing_carry {
        let row = b_idx / 7 + 1;
        let col = b_idx % 7 + 1;
        format!(
            "Khớp {matched_count}/{target_count} ô · Còn trống ô chủ lực {carry_name} (H{row}-Ô{col})"
        )
    } else {
        format!(
            "Khớp {matched_count}/{target_count} ô bài ghim · {} tướng đứng lệch ô",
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

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn draw_synthetic_unit_crop(stars: u8) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(84, 54, Rgba([18, 24, 34, 255]));
        // Framed allied green HP bar at y = 18..21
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
            vec![OccupiedSlot { index: 4, stars: 2 }, OccupiedSlot { index: 27, stars: 1 }],
            vec![OccupiedSlot { index: 0, stars: 1 }],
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
}
