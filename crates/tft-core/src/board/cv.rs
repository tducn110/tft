use crate::coords::{HudAnchor, crop_region_anchored};
use crate::types::{HudCalibration, OccupiedSlot};
use image::RgbaImage;

/// Detect whether an allied unit occupies a board hex or bench slot crop by
/// locating its framed horizontal HP bar (standard green/teal or Colorblind gold/yellow)
/// and classifying its star cluster (`1`, `2`, or `3` stars).
pub fn detect_slot_unit(crop: &RgbaImage) -> Option<u8> {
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

fn find_hp_bar_row(
    crop: &RgbaImage,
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
        if let Some(crop) = crop_region_anchored(frame, rect, cal, HudAnchor::Center) {
            if let Some(stars) = detect_slot_unit(&crop) {
                hexes.push(OccupiedSlot::cv(idx as u8, stars));
            }
        }
    }
    // Reject impossible unit counts caused by full-screen arena transition VFX.
    if hexes.len() > 14 {
        hexes.clear();
    }

    let mut bench = Vec::new();
    for (idx, rect) in cal.bench_slots.iter().copied().enumerate() {
        if let Some(crop) = crop_region_anchored(frame, rect, cal, HudAnchor::Center) {
            if let Some(stars) = detect_slot_unit(&crop) {
                bench.push(OccupiedSlot::cv(idx as u8, stars));
            }
        }
    }

    (hexes, bench)
}

/// Detect how many of the 10 left-side item bench slots currently hold an item icon
/// by checking for colorful/high-contrast icon pixels (rejecting empty dark or uniform crops).
pub fn scan_item_bench_cv(frame: &RgbaImage, cal: &HudCalibration) -> usize {
    if cal.validate().is_err() || frame.width() < 64 || frame.height() < 64 {
        return 0;
    }
    cal.item_bench_slots
        .iter()
        .copied()
        .filter(|rect| {
            crop_region_anchored(frame, *rect, cal, HudAnchor::Center)
                .is_some_and(|c| detect_item_slot_occupied(&c))
        })
        .count()
}

pub fn detect_item_slot_occupied(crop: &RgbaImage) -> bool {
    let w = crop.width();
    let h = crop.height();
    let total = (w as usize).saturating_mul(h as usize);
    if w < 10 || h < 10 || total == 0 {
        return false;
    }
    let mut colorful = 0usize;
    let mut min_luma = 255u8;
    let mut max_luma = 0u8;
    for px in crop.pixels() {
        let [r, g, b, _] = px.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let luma = (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as u8;
        min_luma = min_luma.min(luma);
        max_luma = max_luma.max(luma);
        if max_c >= 90 && max_c.saturating_sub(min_c) >= 38 {
            colorful += 1;
        }
    }
    max_luma.saturating_sub(min_luma) >= 55 && colorful * 100 >= total * 12
}

/// Fast visual detector (<0.5ms) checking whether all 3 center-screen Augment title banners
/// (Silver dark, Gold metallic, or Prismatic bright/violet) are simultaneously visible on `frame`.
pub fn detect_augment_modal_cv(frame: &RgbaImage, cal: &HudCalibration) -> bool {
    if cal.validate().is_err() || frame.width() < 64 || frame.height() < 64 {
        return false;
    }
    let mut border_lumas = [0i32; 3];
    for (slot_idx, rect) in cal.augment_slots.iter().copied().enumerate() {
        let Some(crop) = crop_region_anchored(frame, rect, cal, HudAnchor::Center) else {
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
        let silver_ok = dark * 100 >= total * 45
            && bright * 1000 >= total * 12
            && bright * 100 <= total * 50;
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
