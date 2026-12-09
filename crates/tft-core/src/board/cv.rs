use crate::calibration::ResolvedLayout;
use crate::observation::{BoardOwner, BoardScanStatus, SceneKind};
use crate::types::{HudCalibration, OccupiedSlot};
use image::{GenericImageView, Rgba, RgbaImage};

/// Detect whether an allied unit occupies a board hex or bench slot crop by
/// locating its framed horizontal HP bar (standard green/teal or Colorblind gold/yellow)
/// and classifying its star cluster (`1`, `2`, or `3` stars).
pub fn detect_slot_unit<I: GenericImageView<Pixel = Rgba<u8>>>(crop: &I) -> Option<u8> {
    let w = crop.width();
    let h = crop.height();
    if w < 16 || h < 12 {
        return None;
    }

    let hp_y = find_hp_bar_row(crop, is_allied_hp_fill, (w / 5).max(8) as usize, false)
        .or_else(|| find_hp_bar_row(crop, is_colorblind_hp_fill, (w / 3).max(12) as usize, true))?;
    // Scan strictly above the HP bar's top dark border so a Colorblind yellow HP bar never triggers 3★ gold classification.
    let y0 = hp_y.saturating_sub(14);
    let y1 = hp_y.saturating_sub(1);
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

fn find_hp_bar_row<I: GenericImageView<Pixel = Rgba<u8>>>(
    crop: &I,
    fill_fn: fn([u8; 4]) -> bool,
    min_run: usize,
    require_both_frames: bool,
) -> Option<u32> {
    let w = crop.width();
    let h = crop.height();
    for y in 1..h.saturating_sub(2) {
        let mut run = 0usize;
        let mut gap = 0usize;
        let mut max_run = 0usize;
        let mut top_framed = 0usize;
        let mut bottom_framed = 0usize;
        let mut cur_top = 0usize;
        let mut cur_bot = 0usize;
        for x in 0..w {
            let px = crop.get_pixel(x, y).0;
            if fill_fn(px) {
                run += 1;
                gap = 0;
                let has_top = is_dark_bar_frame(crop.get_pixel(x, y - 1).0);
                let has_bot = is_dark_bar_frame(crop.get_pixel(x, y + 1).0)
                    || (y + 2 < h && is_dark_bar_frame(crop.get_pixel(x, y + 2).0))
                    || (y + 3 < h && is_dark_bar_frame(crop.get_pixel(x, y + 3).0));
                if has_top {
                    cur_top += 1;
                }
                if has_bot {
                    cur_bot += 1;
                }
                if run > max_run {
                    max_run = run;
                    top_framed = cur_top;
                    bottom_framed = cur_bot;
                }
            } else if run > 0 && gap < 2 && is_dark_bar_frame(px) {
                // Allow 1-2px vertical black 100-HP divider ticks inside a single HP bar.
                gap += 1;
            } else {
                run = 0;
                gap = 0;
                cur_top = 0;
                cur_bot = 0;
            }
        }
        if max_run >= min_run {
            let framed_ok = if require_both_frames {
                top_framed * 3 >= max_run && bottom_framed * 3 >= max_run
            } else {
                (top_framed.max(bottom_framed)) * 3 >= max_run
                    || (top_framed + bottom_framed) * 2 >= max_run
            };
            if framed_ok {
                return Some(y);
            }
        }
    }
    None
}

fn is_allied_hp_fill([r, g, b, _]: [u8; 4]) -> bool {
    g >= 145 && g > r.saturating_add(30) && g >= b.saturating_sub(16) && r <= 155
}

/// TFT Colorblind mode uses an amber/yellow allied HP bar instead of green/teal.
fn is_colorblind_hp_fill([r, g, b, _]: [u8; 4]) -> bool {
    r >= 195 && g >= 175 && b <= 95 && r.abs_diff(g) <= 48 && g.saturating_sub(b) >= 95
}

fn is_enemy_hp_fill([r, g, b, _]: [u8; 4]) -> bool {
    r >= 175 && r > g.saturating_add(55) && r > b.saturating_add(55)
}

fn is_dark_bar_frame([r, g, b, _]: [u8; 4]) -> bool {
    r <= 62 && g <= 72 && b <= 82
}

/// Detect whether a slot crop contains a framed red/crimson enemy HP bar.
pub fn detect_enemy_hp_bar<I: GenericImageView<Pixel = Rgba<u8>>>(crop: &I) -> bool {
    let w = crop.width();
    let h = crop.height();
    if w < 16 || h < 12 {
        return false;
    }
    find_hp_bar_row(crop, is_enemy_hp_fill, (w / 5).max(8) as usize, false).is_some()
}

/// Compact 64-bit visual fingerprint of the unit body region (lower 60% of the hex/bench crop),
/// combining 4x4 spatial luma/chroma structure with quantized global RGB color so unit swaps
/// and champion replacements are detected even under stable occupancy/stars.
pub fn compute_slot_visual_hash<I: GenericImageView<Pixel = Rgba<u8>>>(crop: &I) -> u64 {
    let w = crop.width();
    let h = crop.height();
    if w < 8 || h < 5 {
        return 0;
    }
    let y_start = (h * 2) / 5;
    let body_h = (h - y_start).max(4);
    let mut cell_r = [0u64; 16];
    let mut cell_g = [0u64; 16];
    let mut cell_b = [0u64; 16];
    let mut cell_n = [0u64; 16];

    for y in y_start..h {
        let gy = (((y - y_start) * 4) / body_h).min(3) as usize;
        for x in 0..w {
            let gx = ((x * 4) / w).min(3) as usize;
            let idx = gy * 4 + gx;
            let [r, g, b, _] = crop.get_pixel(x, y).0;
            cell_r[idx] += r as u64;
            cell_g[idx] += g as u64;
            cell_b[idx] += b as u64;
            cell_n[idx] += 1;
        }
    }

    let mut mean_r = [0i32; 16];
    let mut mean_g = [0i32; 16];
    let mut mean_b = [0i32; 16];
    let mut mean_luma = [0i32; 16];
    let mut total_luma = 0i32;
    let mut sum_r = 0i32;
    let mut sum_g = 0i32;
    let mut sum_b = 0i32;
    for i in 0..16 {
        let n = cell_n[i].max(1) as i32;
        mean_r[i] = (cell_r[i] as i32) / n;
        mean_g[i] = (cell_g[i] as i32) / n;
        mean_b[i] = (cell_b[i] as i32) / n;
        mean_luma[i] = (mean_r[i] * 77 + mean_g[i] * 150 + mean_b[i] * 29) >> 8;
        total_luma += mean_luma[i];
        sum_r += mean_r[i];
        sum_g += mean_g[i];
        sum_b += mean_b[i];
    }
    let avg_luma = total_luma / 16;
    let avg_r = (sum_r / 16).clamp(0, 255) as u64;
    let avg_g = (sum_g / 16).clamp(0, 255) as u64;
    let avg_b = (sum_b / 16).clamp(0, 255) as u64;

    let mut hash = 0u64;
    // Bits 0..16: 4x4 spatial luma relative to patch mean
    for i in 0..16 {
        if mean_luma[i] > avg_luma + 2 {
            hash |= 1u64 << i;
        }
    }
    // Bits 16..32: 4x4 warm-vs-cool chroma polarity
    for i in 0..16 {
        if mean_r[i] > mean_b[i] + 8 {
            hash |= 1u64 << (16 + i);
        }
    }
    // Bits 32..48: 4x4 green-dominance chroma polarity
    for i in 0..16 {
        if mean_g[i] > mean_r[i] + 8 {
            hash |= 1u64 << (32 + i);
        }
    }
    // Bits 48..64: coarse quantized RGB444 + quadrant contrast (16 bits)
    let rgb444 = ((avg_r >> 4) << 8) | ((avg_g >> 4) << 4) | (avg_b >> 4);
    let contrast_bits = ((mean_r[0] > mean_r[15]) as u64)
        | (((mean_b[3] > mean_b[12]) as u64) << 1)
        | (((avg_r > avg_b + 20) as u64) << 2)
        | (((avg_b > avg_r + 20) as u64) << 3);
    hash |= (rgb444 | (contrast_bits << 12)) << 48;
    hash
}

pub fn visual_hash_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

#[derive(Debug, Clone, Default)]
pub struct BoardCvScan {
    pub hexes: Vec<OccupiedSlot>,
    pub bench: Vec<OccupiedSlot>,
    pub enemy_hex_count: usize,
    pub raw_hex_count: usize,
    pub scan_status: BoardScanStatus,
    pub owner: BoardOwner,
}

/// Detailed board + bench CV scan using a resolved viewport layout.
/// Separates `Detected`, `ConfirmedEmpty`, `Occluded`, and `ViewingOpponent`.
pub fn scan_board_and_bench_detailed(frame: &RgbaImage, layout: &ResolvedLayout) -> BoardCvScan {
    if frame.width() < 64 || frame.height() < 64 {
        return BoardCvScan {
            scan_status: BoardScanStatus::InvalidLayout,
            owner: BoardOwner::Unknown,
            ..Default::default()
        };
    }

    let mut hexes = Vec::new();
    let mut enemy_hex_count = 0usize;
    for (idx, rect) in layout.board_hexes.iter().copied().enumerate() {
        if let Some(sub) = layout.view(frame, rect) {
            let view = &*sub;
            if let Some(stars) = detect_slot_unit(view) {
                let vhash = compute_slot_visual_hash(view);
                hexes.push(OccupiedSlot::cv_with_hash(idx as u8, stars, vhash));
            } else if detect_enemy_hp_bar(view) {
                enemy_hex_count += 1;
            }
        }
    }

    let raw_hex_count = hexes.len();
    let mut bench = Vec::new();
    for (idx, rect) in layout.bench_slots.iter().copied().enumerate() {
        if let Some(sub) = layout.view(frame, rect) {
            let view = &*sub;
            if let Some(stars) = detect_slot_unit(view) {
                let vhash = compute_slot_visual_hash(view);
                bench.push(OccupiedSlot::cv_with_hash(idx as u8, stars, vhash));
            }
        }
    }

    if raw_hex_count > 14 {
        hexes.clear();
        return BoardCvScan {
            hexes,
            bench,
            enemy_hex_count,
            raw_hex_count,
            scan_status: BoardScanStatus::Occluded,
            owner: BoardOwner::Unknown,
        };
    }

    if hexes.is_empty() && bench.is_empty() && enemy_hex_count >= 2 {
        return BoardCvScan {
            hexes,
            bench,
            enemy_hex_count,
            raw_hex_count,
            scan_status: BoardScanStatus::ViewingOpponent,
            owner: BoardOwner::OpponentBoard,
        };
    }

    if !hexes.is_empty() || !bench.is_empty() {
        return BoardCvScan {
            hexes,
            bench,
            enemy_hex_count,
            raw_hex_count,
            scan_status: BoardScanStatus::Detected,
            owner: BoardOwner::SelfBoard,
        };
    }

    BoardCvScan {
        hexes,
        bench,
        enemy_hex_count,
        raw_hex_count,
        scan_status: BoardScanStatus::ConfirmedEmpty,
        owner: BoardOwner::SelfBoard,
    }
}

/// Scan all 28 player board hexes and 9 bench slots on a captured client frame.
pub fn scan_board_and_bench_cv(
    frame: &RgbaImage,
    cal: &HudCalibration,
) -> (Vec<OccupiedSlot>, Vec<OccupiedSlot>) {
    let Some(layout) = ResolvedLayout::from_prior((frame.width(), frame.height()), cal) else {
        return (Vec::new(), Vec::new());
    };
    let detailed = scan_board_and_bench_detailed(frame, &layout);
    (detailed.hexes, detailed.bench)
}

/// Detect exact occupied item bench slot indices `0..10` using a resolved layout.
pub fn scan_item_bench_slots_cv(frame: &RgbaImage, layout: &ResolvedLayout) -> Vec<u8> {
    if frame.width() < 64 || frame.height() < 64 {
        return Vec::new();
    }
    layout
        .item_bench_slots
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(idx, rect)| {
            layout
                .view(frame, rect)
                .filter(|v| detect_item_slot_occupied(&**v))
                .map(|_| idx as u8)
        })
        .collect()
}

/// Detect how many of the 10 left-side item bench slots currently hold an item icon
/// by checking for colorful/high-contrast icon pixels (rejecting empty dark or uniform crops).
pub fn scan_item_bench_cv(frame: &RgbaImage, cal: &HudCalibration) -> usize {
    let Some(layout) = ResolvedLayout::from_prior((frame.width(), frame.height()), cal) else {
        return 0;
    };
    scan_item_bench_slots_cv(frame, &layout).len()
}

pub fn detect_item_slot_occupied<I: GenericImageView<Pixel = Rgba<u8>>>(crop: &I) -> bool {
    let w = crop.width();
    let h = crop.height();
    let total = (w as usize).saturating_mul(h as usize);
    if w < 10 || h < 10 || total == 0 {
        return false;
    }
    let mut colorful = 0usize;
    let mut min_luma = 255u8;
    let mut max_luma = 0u8;
    for y in 0..h {
        for x in 0..w {
            let [r, g, b, _] = crop.get_pixel(x, y).0;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let luma = (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as u8;
            min_luma = min_luma.min(luma);
            max_luma = max_luma.max(luma);
            if max_c >= 90 && max_c.saturating_sub(min_c) >= 38 {
                colorful += 1;
            }
        }
    }
    max_luma.saturating_sub(min_luma) >= 55 && colorful * 100 >= total * 12
}

/// Fast visual detector (<0.5ms) checking whether all 3 center-screen Augment title banners
/// (Silver dark, Gold metallic, or Prismatic bright/violet) are simultaneously visible on `frame`.
pub fn detect_augment_modal_cv_resolved(frame: &RgbaImage, layout: &ResolvedLayout) -> bool {
    if frame.width() < 64 || frame.height() < 64 {
        return false;
    }
    let mut border_lumas = [0i32; 3];
    for (slot_idx, rect) in layout.augment_slots.iter().copied().enumerate() {
        let Some(crop) = layout.view(frame, rect) else {
            return false;
        };
        let w = crop.width();
        let h = crop.height();
        let total = (w as usize).saturating_mul(h as usize);
        if w < 20 || h < 10 || total == 0 {
            return false;
        }

        let mut border_sum = 0i64;
        let mut border_cnt = 0i64;
        let mut border_edges = 0usize;
        for y in 0..h {
            if y < 2 || y >= h - 2 {
                let mut prev_b = 0i32;
                for x in 0..w {
                    let [r, g, b, _] = crop.get_pixel(x, y).0;
                    let luma = (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as i32;
                    border_sum += luma as i64;
                    border_cnt += 1;
                    if x > 0 && (luma - prev_b).abs() >= 45 {
                        border_edges += 1;
                    }
                    prev_b = luma;
                }
            }
        }
        if border_edges > (w as usize) / 2 {
            return false;
        }
        let border_mean = (border_sum / border_cnt.max(1)) as i32;
        border_lumas[slot_idx] = border_mean;

        let mut dark = 0usize;
        let mut bright = 0usize;
        let mut near_bg = 0usize;
        let mut text_contrast = 0usize;
        let mut edges = 0usize;
        for y in 0..h {
            let mut prev_luma = 0i32;
            for x in 0..w {
                let [r, g, b, _] = crop.get_pixel(x, y).0;
                let luma = (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as i32;
                if luma <= 95 {
                    dark += 1;
                } else if luma >= 180 {
                    bright += 1;
                }
                if (luma - border_mean).abs() <= 42 {
                    near_bg += 1;
                } else if (luma - border_mean).abs() >= 50 {
                    text_contrast += 1;
                }
                if x > 0 && (luma - prev_luma).abs() >= 55 {
                    edges += 1;
                }
                prev_luma = luma;
            }
        }
        let silver_ok =
            dark * 100 >= total * 45 && bright * 1000 >= total * 12 && bright * 100 <= total * 50;
        let metallic_or_prismatic_ok = border_mean >= 75
            && near_bg * 100 >= total * 45
            && text_contrast * 1000 >= total * 12
            && text_contrast * 100 <= total * 50;
        if !(edges >= 12 && (silver_ok || metallic_or_prismatic_ok)) {
            return false;
        }
    }
    let min_b = border_lumas.into_iter().min().unwrap_or(0);
    let max_b = border_lumas.into_iter().max().unwrap_or(0);
    max_b - min_b <= 45
}

pub fn detect_augment_modal_cv(frame: &RgbaImage, cal: &HudCalibration) -> bool {
    let Some(layout) = ResolvedLayout::from_prior((frame.width(), frame.height()), cal) else {
        return false;
    };
    detect_augment_modal_cv_resolved(frame, &layout)
}

/// Classify the active in-game scene from visual modal/board/shop signals.
pub fn classify_scene(
    augment_modal_cv: bool,
    has_augments: bool,
    board_scan: &BoardCvScan,
    has_shop: bool,
) -> SceneKind {
    if augment_modal_cv || has_augments {
        return SceneKind::AugmentSelect;
    }
    match board_scan.scan_status {
        BoardScanStatus::ViewingOpponent => SceneKind::ScoutingOpponent,
        BoardScanStatus::Occluded => SceneKind::Transition,
        BoardScanStatus::InvalidLayout | BoardScanStatus::Unknown => SceneKind::Unknown,
        BoardScanStatus::Detected | BoardScanStatus::ConfirmedEmpty => {
            if board_scan.enemy_hex_count > 0 && !has_shop {
                SceneKind::Combat
            } else {
                SceneKind::Planning
            }
        }
    }
}
