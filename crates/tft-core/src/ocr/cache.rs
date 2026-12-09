use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CropFingerprint {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) min_luma: u8,
    pub(super) max_luma: u8,
    pub(super) cells: [u8; 128],
}

impl CropFingerprint {
    pub(super) fn has_text_signal(&self, tuning: &Tuning) -> bool {
        self.max_luma.saturating_sub(self.min_luma) >= tuning.ocr_text_signal_min_range
    }
}

/// Compact 16x8 grayscale thumbnail computed directly from a borrowed `GenericImageView`
/// (zero heap allocations on OCR cache hit) for tolerant change detection under 3D arena shimmer
/// and instant blank-region filtering.
pub(super) fn compute_crop_fingerprint<I: GenericImageView<Pixel = Rgba<u8>>>(
    crop: &I,
) -> CropFingerprint {
    let w = crop.width().max(1);
    let h = crop.height().max(1);
    let mut sum = [0u32; 128];
    let mut cnt = [0u32; 128];
    let mut min_luma = u8::MAX;
    let mut max_luma = 0u8;
    let step_x = (w / 48).max(1);
    let step_y = (h / 24).max(1);
    let mut y = 0;
    while y < h {
        let gy = ((y * 8) / h).min(7) as usize;
        let mut x = 0;
        while x < w {
            let gx = ((x * 16) / w).min(15) as usize;
            let [r, g, b, _] = crop.get_pixel(x, y).0;
            let luma = (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as u8;
            min_luma = min_luma.min(luma);
            max_luma = max_luma.max(luma);
            let idx = gy * 16 + gx;
            sum[idx] += luma as u32;
            cnt[idx] += 1;
            x += step_x;
        }
        y += step_y;
    }
    let mut cells = [0u8; 128];
    for i in 0..128 {
        if cnt[i] > 0 {
            cells[i] = (sum[i] / cnt[i]) as u8;
        }
    }
    if min_luma == u8::MAX {
        min_luma = 0;
    }
    CropFingerprint {
        width: crop.width(),
        height: crop.height(),
        min_luma,
        max_luma,
        cells,
    }
}

pub(super) fn fingerprint_matches(
    a: &CropFingerprint,
    b: &CropFingerprint,
    tuning: &Tuning,
) -> bool {
    if a.width != b.width || a.height != b.height {
        return false;
    }
    let mut sum_abs = 0u32;
    for i in 0..128 {
        let diff = a.cells[i].abs_diff(b.cells[i]) as u32;
        if diff > tuning.ocr_cache_cell_max_diff as u32 {
            return false;
        }
        sum_abs += diff;
    }
    sum_abs <= tuning.ocr_cache_sum_max_diff
}

pub(super) fn fingerprint_matches_strict(
    a: &CropFingerprint,
    b: &CropFingerprint,
    tuning: &Tuning,
) -> bool {
    if a.width != b.width || a.height != b.height {
        return false;
    }
    let mut sum_abs = 0u32;
    for i in 0..128 {
        let diff = a.cells[i].abs_diff(b.cells[i]) as u32;
        if diff > tuning.ocr_cache_strict_cell_max_diff as u32 {
            return false;
        }
        sum_abs += diff;
    }
    sum_abs <= tuning.ocr_cache_strict_sum_max_diff
}

pub(super) fn cross_cache_group(key: &str) -> Option<&'static str> {
    match key {
        "shop_0" | "shop_1" | "shop_2" | "shop_3" | "shop_4" => Some("shop"),
        "aug_0" | "aug_1" | "aug_2" => Some("aug"),
        "stage" => Some("stage"),
        "gold" => Some("gold"),
        "level" => Some("level"),
        "xp" => Some("xp"),
        "round_timer" => Some("round_timer"),
        _ => None,
    }
}

pub(super) fn can_promote_to_cross_cache(key: &str, text: &str, tuning: &Tuning) -> bool {
    let trimmed = text.trim();
    match key {
        "stage" => parse_stage_text(trimmed).is_some(),
        "gold" => parse_uint_text(trimmed, 0, 255).is_some(),
        "level" => parse_uint_text(trimmed, 1, MAX_LEVEL).is_some(),
        "xp" => parse_xp_text(trimmed).is_some(),
        "round_timer" => parse_timer_text(trimmed).is_some(),
        _ if key.starts_with("shop_") => trimmed.chars().count() >= tuning.shop_min_chars as usize,
        _ if key.starts_with("aug_") => {
            trimmed.chars().count() >= tuning.augment_min_chars as usize
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(v: u8) -> RgbaImage {
        RgbaImage::from_pixel(96, 32, Rgba([v, v, v, 255]))
    }

    #[test]
    fn cache_and_text_signal_thresholds_follow_tuning() {
        let default = Tuning::default();
        let (a, b) = (
            compute_crop_fingerprint(&flat(100)),
            compute_crop_fingerprint(&flat(104)),
        );
        // 4 luma of uniform drift across 128 cells = 512 total: over the default 384 budget, inside a looser one.
        assert!(!fingerprint_matches(&a, &b, &default));
        let loose = Tuning {
            ocr_cache_sum_max_diff: 128 * 4,
            ..default.clone()
        };
        assert!(fingerprint_matches(&a, &b, &loose));
        // The cross-slot cache keeps its own, stricter budget.
        assert!(!fingerprint_matches_strict(&a, &b, &loose));

        let mut text = flat(20);
        for y in 0..32 {
            for x in 0..48 {
                text.put_pixel(x, y, Rgba([60, 60, 60, 255]));
            }
        }
        let fp = compute_crop_fingerprint(&text);
        assert!(fp.has_text_signal(&default));
        assert!(!fp.has_text_signal(&Tuning {
            ocr_text_signal_min_range: 60,
            ..default.clone()
        }));

        // Shop/augment minimum text length is a single knob shared by the cache and the DBNet fallback.
        assert!(can_promote_to_cross_cache("shop_0", "Ah", &default));
        assert!(!can_promote_to_cross_cache(
            "shop_0",
            "Ah",
            &Tuning {
                shop_min_chars: 3,
                ..default.clone()
            }
        ));
        assert!(!can_promote_to_cross_cache(
            "aug_1",
            "Túi Đồ",
            &Tuning {
                augment_min_chars: 8,
                ..default
            }
        ));
    }
}
