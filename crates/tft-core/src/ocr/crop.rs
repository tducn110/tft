use super::*;

pub(super) fn luma_u8(px: Rgba<u8>) -> u8 {
    let [r, g, b, _] = px.0;
    (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as u8
}

/// Extract a tightly-cropped RGB single-line box directly from a borrowed `GenericImageView`
/// for direct CRNN recognition (no intermediate `RgbaImage` clone or fixed-factor upscale).
pub(super) fn extract_single_line_rgb<I: GenericImageView<Pixel = Rgba<u8>>>(crop: &I) -> RgbImage {
    let w = crop.width().max(1);
    let h = crop.height().max(1);

    let corners = [
        luma_u8(crop.get_pixel(0, 0)),
        luma_u8(crop.get_pixel(w - 1, 0)),
        luma_u8(crop.get_pixel(0, h - 1)),
        luma_u8(crop.get_pixel(w - 1, h - 1)),
    ];
    let bg_luma = (corners.iter().map(|&v| v as u32).sum::<u32>() / 4) as u8;

    let mut max_diff = 0u8;
    for y in 0..h {
        for x in 0..w {
            let diff = luma_u8(crop.get_pixel(x, y)).abs_diff(bg_luma);
            if diff > max_diff {
                max_diff = diff;
            }
        }
    }

    let thresh = (max_diff / 3).max(20);
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for y in 0..h {
        for x in 0..w {
            if luma_u8(crop.get_pixel(x, y)).abs_diff(bg_luma) >= thresh {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }

    let (x0, y0, x1, y1) =
        if min_x <= max_x && min_y <= max_y && (max_x - min_x + 1) >= 4 && (max_y - min_y + 1) >= 4
        {
            let bh = max_y - min_y + 1;
            let pad_x = (bh / 3).clamp(3, 12);
            let pad_y = (bh / 5).clamp(2, 8);
            (
                min_x.saturating_sub(pad_x),
                min_y.saturating_sub(pad_y),
                (max_x + pad_x + 1).min(w),
                (max_y + pad_y + 1).min(h),
            )
        } else {
            (0, 0, w, h)
        };

    let out_w = (x1 - x0).max(1);
    let out_h = (y1 - y0).max(1);
    let mut rgb = RgbImage::new(out_w, out_h);
    for dy in 0..out_h {
        for dx in 0..out_w {
            let [r, g, b, _] = crop.get_pixel(x0 + dx, y0 + dy).0;
            rgb.put_pixel(dx, dy, Rgb([r, g, b]));
        }
    }
    rgb
}

/// Resolution-normalized HUD crop preparation on any borrowed `GenericImageView`
/// so 1440p crops do not trigger redundant multi-x upscaling before DBNet fallback.
pub fn prepare_hud_crop_view<I: GenericImageView<Pixel = Rgba<u8>>>(
    crop: &I,
) -> anyhow::Result<RgbImage> {
    let cw = crop.width();
    let ch = crop.height();
    anyhow::ensure!(cw > 0 && ch > 0, "OCR crop is empty");

    let (w, h) = if ch > 120 {
        let max_side = cw.max(ch) as f64;
        let scale = if max_side > 512.0 {
            512.0 / max_side
        } else {
            1.2f64.min(512.0 / max_side)
        };
        (
            (cw as f64 * scale).round().clamp(96.0, 512.0) as u32,
            (ch as f64 * scale).round().clamp(48.0, 512.0) as u32,
        )
    } else {
        let scale = (56.0 / ch as f64).clamp(0.5, 2.2);
        (
            (cw as f64 * scale).round().clamp(96.0, 448.0) as u32,
            (ch as f64 * scale).round().clamp(40.0, 140.0) as u32,
        )
    };
    let resized = imageops::resize(crop, w, h, imageops::FilterType::Triangle);

    let pad = 12u32;
    let mut canvas = RgbImage::from_pixel(w + pad * 2, h + pad * 2, Rgb([12, 16, 24]));
    for y in 0..h {
        for x in 0..w {
            let [r, g, b, _] = resized.get_pixel(x, y).0;
            canvas.put_pixel(x + pad, y + pad, Rgb([r, g, b]));
        }
    }
    Ok(canvas)
}

/// Upscale small HUD crops and add a dark padding border so PP-OCRv5 DBNet
/// reliably detects tight single-line labels without resolution-dependent bloat.
pub fn prepare_hud_crop(crop: &RgbaImage) -> anyhow::Result<RgbImage> {
    prepare_hud_crop_view(crop)
}
