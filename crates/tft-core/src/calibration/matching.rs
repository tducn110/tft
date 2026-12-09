use super::*;

/// Fast pure-Rust Normalized Cross-Correlation (NCC) template matcher.
/// Performs a coarse stride-2 pass inside `search_rect` followed by 1px local refinement.
pub fn match_template_ncc(
    frame: &RgbaImage,
    search_rect: (u32, u32, u32, u32),
    template: &AnchorTemplate,
) -> Option<(u32, u32, f32)> {
    match_luma_ncc(
        frame,
        search_rect,
        template.width,
        template.height,
        &template.luma,
    )
}

pub(super) fn match_luma_ncc(
    frame: &RgbaImage,
    search_rect: (u32, u32, u32, u32),
    tw: u32,
    th: u32,
    tpl_luma: &[u8],
) -> Option<(u32, u32, f32)> {
    let (sx, sy, sw, sh) = search_rect;
    if tw < 4 || th < 4 || sw < tw || sh < th {
        return None;
    }
    if sx + sw > frame.width() || sy + sh > frame.height() {
        return None;
    }
    let n = (tw as usize) * (th as usize);
    if tpl_luma.len() != n {
        return None;
    }

    let tpl_mean: f64 = tpl_luma.iter().map(|&v| v as f64).sum::<f64>() / n as f64;
    let mut tpl_zero = Vec::with_capacity(n);
    let mut tpl_norm_sq = 0.0f64;
    for &v in tpl_luma {
        let d = v as f64 - tpl_mean;
        tpl_zero.push(d);
        tpl_norm_sq += d * d;
    }
    if tpl_norm_sq <= 1e-3 {
        return None;
    }

    // Precompute frame luma inside the bounded search region once.
    let mut patch = vec![0.0f64; (sw as usize) * (sh as usize)];
    for py in 0..sh {
        for px in 0..sw {
            let [r, g, b, _] = frame.get_pixel(sx + px, sy + py).0;
            let luma = (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as f64;
            patch[(py as usize) * (sw as usize) + (px as usize)] = luma;
        }
    }

    let eval_ncc = |ox: u32, oy: u32| -> f32 {
        let mut sum = 0.0f64;
        for ty in 0..th {
            let row_off = ((oy + ty) as usize) * (sw as usize) + (ox as usize);
            for tx in 0..tw {
                sum += patch[row_off + tx as usize];
            }
        }
        let mean = sum / n as f64;
        let mut dot = 0.0f64;
        let mut img_norm_sq = 0.0f64;
        for ty in 0..th {
            let row_off = ((oy + ty) as usize) * (sw as usize) + (ox as usize);
            let tpl_off = (ty as usize) * (tw as usize);
            for tx in 0..tw {
                let d = patch[row_off + tx as usize] - mean;
                dot += d * tpl_zero[tpl_off + tx as usize];
                img_norm_sq += d * d;
            }
        }
        let denom = (tpl_norm_sq * img_norm_sq).sqrt();
        if denom <= 1e-6 {
            0.0
        } else {
            (dot / denom) as f32
        }
    };

    let max_ox = sw - tw;
    let max_oy = sh - th;
    let mut best_ox = 0u32;
    let mut best_oy = 0u32;
    let mut best_score = -2.0f32;

    let mut oy = 0;
    while oy <= max_oy {
        let mut ox = 0;
        while ox <= max_ox {
            let score = eval_ncc(ox, oy);
            if score > best_score {
                best_score = score;
                best_ox = ox;
                best_oy = oy;
            }
            ox += 2;
        }
        oy += 2;
    }

    // 1px refinement around coarse peak.
    let rx0 = best_ox.saturating_sub(2);
    let rx1 = (best_ox + 2).min(max_ox);
    let ry0 = best_oy.saturating_sub(2);
    let ry1 = (best_oy + 2).min(max_oy);
    for cy in ry0..=ry1 {
        for cx in rx0..=rx1 {
            let score = eval_ncc(cx, cy);
            if score > best_score {
                best_score = score;
                best_ox = cx;
                best_oy = cy;
            }
        }
    }

    (best_score > -1.5).then_some((sx + best_ox, sy + best_oy, best_score))
}
