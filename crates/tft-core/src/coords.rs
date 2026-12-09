use crate::types::{
    HudCalibration, NormalizedRect, default_augment_slots, default_bench_slots,
    default_board_hexes, default_inspect_panel, default_trait_panel,
};
use image::{RgbaImage, imageops};

impl NormalizedRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Apply global offset/scale adjustments and clamp into `[0.0, 1.0]`.
    fn is_valid(&self) -> bool {
        [self.x, self.y, self.w, self.h].iter().all(|v| v.is_finite())
            && self.x >= 0.0 && self.y >= 0.0 && self.w > 0.0 && self.h > 0.0
            && self.x + self.w <= 1.0 && self.y + self.h <= 1.0
    }

    pub fn adjusted(&self, cal: &HudCalibration) -> Option<Self> {
        if !self.is_valid() || !cal.valid_transform() { return None; }
        let cx = 0.5 + (self.x - 0.5) * cal.scale_x + cal.offset_x;
        let cy = 0.5 + (self.y - 0.5) * cal.scale_y + cal.offset_y;
        let cw = (self.w * cal.scale_x).clamp(0.01, 1.0);
        let ch = (self.h * cal.scale_y).clamp(0.01, 1.0);
        Some(Self {
            x: cx.clamp(0.0, 1.0 - cw),
            y: cy.clamp(0.0, 1.0 - ch),
            w: cw,
            h: ch,
        })
    }

    /// Convert normalized coordinates into clamped `(x, y, width, height)` pixels.
    pub fn to_pixel_rect(&self, img_w: u32, img_h: u32) -> Option<(u32, u32, u32, u32)> {
        if img_w < 16 || img_h < 16 || !self.is_valid() {
            return None;
        }
        let x = ((self.x.clamp(0.0, 1.0)) * img_w as f32).round() as u32;
        let y = ((self.y.clamp(0.0, 1.0)) * img_h as f32).round() as u32;
        let w = ((self.w.clamp(0.0, 1.0)) * img_w as f32)
            .round()
            .max(1.0) as u32;
        let h = ((self.h.clamp(0.0, 1.0)) * img_h as f32)
            .round()
            .max(1.0) as u32;

        let x = x.min(img_w - 1);
        let y = y.min(img_h - 1);
        let w = w.min(img_w - x);
        let h = h.min(img_h - y);
        (w > 0 && h > 0).then_some((x, y, w, h))
    }
}

impl HudCalibration {
    fn valid_transform(&self) -> bool {
        [self.offset_x, self.offset_y, self.scale_x, self.scale_y].iter().all(|v| v.is_finite())
            && self.scale_x > 0.0 && self.scale_y > 0.0
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.valid_transform(), "Calibration requires finite offsets and positive finite scales");
        for rect in [self.stage, self.gold, self.level, self.trait_panel, self.inspect_panel]
            .iter()
            .chain(&self.shop_slots)
            .chain(&self.augment_slots)
            .chain(&self.board_hexes)
            .chain(&self.bench_slots)
        {
            anyhow::ensure!(rect.is_valid(), "OCR rectangles must have positive size and fit within [0, 1]");
        }
        Ok(())
    }
}

impl Default for HudCalibration {
    /// Default normalized HUD regions derived from 1920x1080 TFT layout
    /// (reference: `jfd02/TFT-OCR-BOT/screen_coords.py` + VN client labels).
    fn default() -> Self {
        const W: f32 = 1920.0;
        const H: f32 = 1080.0;
        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            stage: NormalizedRect::new(742.0 / W, 8.0 / H, 150.0 / W, 32.0 / H),
            gold: NormalizedRect::new(864.0 / W, 880.0 / H, 76.0 / W, 32.0 / H),
            level: NormalizedRect::new(260.0 / W, 880.0 / H, 96.0 / W, 32.0 / H),
            shop_slots: [
                NormalizedRect::new(482.0 / W, 1039.0 / H, 134.0 / W, 29.0 / H),
                NormalizedRect::new(683.0 / W, 1039.0 / H, 134.0 / W, 29.0 / H),
                NormalizedRect::new(886.0 / W, 1039.0 / H, 134.0 / W, 29.0 / H),
                NormalizedRect::new(1087.0 / W, 1039.0 / H, 134.0 / W, 29.0 / H),
                NormalizedRect::new(1287.0 / W, 1039.0 / H, 134.0 / W, 29.0 / H),
            ],
            augment_slots: default_augment_slots(),
            board_hexes: default_board_hexes(),
            bench_slots: default_bench_slots(),
            trait_panel: default_trait_panel(),
            inspect_panel: default_inspect_panel(),
        }
    }
}

/// Crop a normalized HUD region from a captured RGBA frame.
pub fn crop_region(frame: &RgbaImage, rect: NormalizedRect, cal: &HudCalibration) -> Option<RgbaImage> {
    let adj = rect.adjusted(cal)?;
    let (x, y, w, h) = adj.to_pixel_rect(frame.width(), frame.height())?;
    Some(imageops::crop_imm(frame, x, y, w, h).to_image())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_1080p_coords_stay_within_bounds() {
        let cal = HudCalibration::default();
        let rects = [
            cal.stage,
            cal.gold,
            cal.level,
            cal.shop_slots[0],
            cal.shop_slots[1],
            cal.shop_slots[2],
            cal.shop_slots[3],
            cal.shop_slots[4],
            cal.augment_slots[0],
            cal.augment_slots[1],
            cal.augment_slots[2],
            cal.trait_panel,
            cal.inspect_panel,
        ];
        for r in rects {
            let (x, y, w, h) = r.to_pixel_rect(1920, 1080).expect("valid 1080p rect");
            assert!(x + w <= 1920);
            assert!(y + h <= 1080);
            assert!(w > 20 && h >= 20);
        }
        // Right-side 8-player inspect column must stay clear of board, bench, and shop crops.
        let (ix, iy, iw, ih) = cal.inspect_panel.to_pixel_rect(1920, 1080).unwrap();
        assert_eq!((ix, iy, iw, ih), (1680, 188, 224, 596));
        for other in cal.board_hexes.iter().chain(&cal.bench_slots).chain(&cal.shop_slots) {
            let (ox, oy, ow, oh) = other.to_pixel_rect(1920, 1080).unwrap();
            let overlaps = ix < ox + ow && ox < ix + iw && iy < oy + oh && oy < iy + ih;
            assert!(!overlaps, "inspect_panel must not overlap {:?}", (ox, oy, ow, oh));
        }
    }

    #[test]
    fn calibration_offset_scales_and_clamps() {
        let mut cal = HudCalibration::default();
        cal.offset_x = 0.02;
        cal.offset_y = -0.01;
        let shifted = cal.gold.adjusted(&cal).unwrap();
        assert!(shifted.x > cal.gold.x);
        assert!(shifted.y < cal.gold.y);
        assert!(shifted.x + shifted.w <= 1.0);
    }

    #[test]
    fn crop_region_scales_across_1440p() {
        let img = RgbaImage::new(2560, 1440);
        let cal = HudCalibration::default();
        let cropped = crop_region(&img, cal.shop_slots[2], &cal).expect("crop ok");
        assert!(cropped.width() > 160);
        assert!(cropped.height() >= 35);
    }
}
