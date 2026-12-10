use crate::types::{
    HudCalibration, NormalizedRect, default_augment_slots, default_bench_slots,
    default_board_hexes, default_inspect_panel, default_item_bench_slots, default_round_timer_rect,
    default_trait_panel, default_unit_inspect_panel, default_xp_rect,
};
use image::{RgbaImage, imageops};
use serde::{Deserialize, Serialize};

/// Horizontal layout anchor used by TFT's height-scaled HUD across aspect ratios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudAnchor {
    Center,
    Left,
    Right,
}

impl NormalizedRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Apply global offset/scale adjustments and clamp into `[0.0, 1.0]`.
    fn is_valid(&self) -> bool {
        [self.x, self.y, self.w, self.h]
            .iter()
            .all(|v| v.is_finite())
            && self.x >= 0.0
            && self.y >= 0.0
            && self.w > 0.0
            && self.h > 0.0
            && self.x + self.w <= 1.0
            && self.y + self.h <= 1.0
    }

    pub fn adjusted(&self, cal: &HudCalibration) -> Option<Self> {
        if !self.is_valid() || !cal.valid_transform() {
            return None;
        }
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
        let w = ((self.w.clamp(0.0, 1.0)) * img_w as f32).round().max(1.0) as u32;
        let h = ((self.h.clamp(0.0, 1.0)) * img_h as f32).round().max(1.0) as u32;

        let x = x.min(img_w - 1);
        let y = y.min(img_h - 1);
        let w = w.min(img_w - x);
        let h = h.min(img_h - y);
        (w > 0 && h > 0).then_some((x, y, w, h))
    }

    /// Project 16:9 normalized coords onto any fullscreen aspect ratio via linear height scaling (`H / 1080`).
    pub fn to_pixel_rect_anchored(
        &self,
        img_w: u32,
        img_h: u32,
        anchor: HudAnchor,
    ) -> Option<(u32, u32, u32, u32)> {
        const REF_W: f32 = 1920.0;
        const REF_H: f32 = 1080.0;
        if img_w < 16 || img_h < 16 || !self.is_valid() {
            return None;
        }
        let scale = img_h as f32 / REF_H;
        let raw_x = match anchor {
            HudAnchor::Center => img_w as f32 * 0.5 + (self.x * REF_W - REF_W * 0.5) * scale,
            HudAnchor::Left => self.x * REF_W * scale,
            HudAnchor::Right => img_w as f32 - (1.0 - self.x) * REF_W * scale,
        };
        let raw_y = self.y * img_h as f32;
        let raw_w = self.w * REF_W * scale;
        let raw_h = self.h * img_h as f32;

        let x = raw_x.round().max(0.0) as u32;
        let y = raw_y.round().max(0.0) as u32;
        let w = raw_w.round().max(1.0) as u32;
        let h = raw_h.round().max(1.0) as u32;

        let x = x.min(img_w - 1);
        let y = y.min(img_h - 1);
        let w = w.min(img_w - x);
        let h = h.min(img_h - y);
        (w > 0 && h > 0).then_some((x, y, w, h))
    }

    /// Project a 16:9 normalized rect onto `(img_w, img_h)` and return normalized `[0.0, 1.0]`
    /// coordinates matching `to_pixel_rect_anchored` pixel-for-pixel.
    pub fn to_normalized_anchored(
        &self,
        img_w: u32,
        img_h: u32,
        anchor: HudAnchor,
    ) -> Option<Self> {
        let (x, y, w, h) = self.to_pixel_rect_anchored(img_w, img_h, anchor)?;
        Some(Self {
            x: x as f32 / img_w as f32,
            y: y as f32 / img_h as f32,
            w: w as f32 / img_w as f32,
            h: h as f32 / img_h as f32,
        })
    }
}

impl HudCalibration {
    fn valid_transform(&self) -> bool {
        [self.offset_x, self.offset_y, self.scale_x, self.scale_y]
            .iter()
            .all(|v| v.is_finite())
            && self.scale_x > 0.0
            && self.scale_y > 0.0
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.valid_transform(),
            "Calibration requires finite offsets and positive finite scales"
        );
        for rect in [
            self.stage,
            self.gold,
            self.level,
            self.xp,
            self.round_timer,
            self.trait_panel,
            self.inspect_panel,
            self.unit_inspect_panel,
        ]
        .iter()
        .chain(&self.shop_slots)
        .chain(&self.augment_slots)
        .chain(&self.board_hexes)
        .chain(&self.bench_slots)
        .chain(&self.item_bench_slots)
        {
            anyhow::ensure!(
                rect.is_valid(),
                "OCR rectangles must have positive size and fit within [0, 1]"
            );
        }
        Ok(())
    }
}

impl Default for HudCalibration {
    /// Default normalized HUD regions for the 1920x1080 TFT Set 19 layout (VN client),
    /// measured on real captures (see ROADMAP Maintenance: ROI Set 19).
    fn default() -> Self {
        const W: f32 = 1920.0;
        const H: f32 = 1080.0;
        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            stage: NormalizedRect::new(742.0 / W, 8.0 / H, 150.0 / W, 32.0 / H),
            // Set 19 layout measured on real 1080p captures: gold pill sits right of centre, level/XP share the shop-bar header.
            gold: NormalizedRect::new(1011.0 / W, 890.0 / H, 54.0 / W, 29.0 / H),
            level: NormalizedRect::new(342.0 / W, 885.0 / H, 70.0 / W, 32.0 / H),
            xp: default_xp_rect(),
            round_timer: default_round_timer_rect(),
            // Name row of each card: starts 4 px inside the card (pitch 202.5) and stops before the cost icon.
            shop_slots: [
                NormalizedRect::new(556.0 / W, 1039.0 / H, 146.0 / W, 29.0 / H),
                NormalizedRect::new(758.5 / W, 1039.0 / H, 146.0 / W, 29.0 / H),
                NormalizedRect::new(961.0 / W, 1039.0 / H, 146.0 / W, 29.0 / H),
                NormalizedRect::new(1163.5 / W, 1039.0 / H, 146.0 / W, 29.0 / H),
                NormalizedRect::new(1366.0 / W, 1039.0 / H, 146.0 / W, 29.0 / H),
            ],
            augment_slots: default_augment_slots(),
            board_hexes: default_board_hexes(),
            bench_slots: default_bench_slots(),
            trait_panel: default_trait_panel(),
            inspect_panel: default_inspect_panel(),
            unit_inspect_panel: default_unit_inspect_panel(),
            item_bench_slots: default_item_bench_slots(),
        }
    }
}

/// Crop a normalized HUD region from a captured RGBA frame.
pub fn crop_region(
    frame: &RgbaImage,
    rect: NormalizedRect,
    cal: &HudCalibration,
) -> Option<RgbaImage> {
    let adj = rect.adjusted(cal)?;
    let (x, y, w, h) = adj.to_pixel_rect(frame.width(), frame.height())?;
    Some(imageops::crop_imm(frame, x, y, w, h).to_image())
}

/// Crop a HUD region using linear height-anchored projection (`H / 1080`) for `Center`, `Left`, or `Right` panels.
pub fn crop_region_anchored(
    frame: &RgbaImage,
    rect: NormalizedRect,
    cal: &HudCalibration,
    anchor: HudAnchor,
) -> Option<RgbaImage> {
    let adj = rect.adjusted(cal)?;
    let (x, y, w, h) = adj.to_pixel_rect_anchored(frame.width(), frame.height(), anchor)?;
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
        assert_eq!((ix, iy, iw, ih), (1680, 165, 224, 645));
        for other in cal
            .board_hexes
            .iter()
            .chain(&cal.bench_slots)
            .chain(&cal.shop_slots)
            .chain(&cal.item_bench_slots)
        {
            let (ox, oy, ow, oh) = other.to_pixel_rect(1920, 1080).unwrap();
            let overlaps = ix < ox + ow && ox < ix + iw && iy < oy + oh && oy < iy + ih;
            assert!(
                !overlaps,
                "inspect_panel must not overlap {:?}",
                (ox, oy, ow, oh)
            );
        }
        // Item bench slots must fit inside 1080p bounds without overlapping board, bench, traits, or level.
        for item_rect in &cal.item_bench_slots {
            let (bx, by, bw, bh) = item_rect.to_pixel_rect(1920, 1080).unwrap();
            assert!(bw >= 20 && bh >= 20 && bx + bw <= 1920 && by + bh <= 1080);
            for other in cal
                .board_hexes
                .iter()
                .chain(&cal.bench_slots)
                .chain(&[cal.trait_panel, cal.level])
            {
                let (ox, oy, ow, oh) = other.to_pixel_rect(1920, 1080).unwrap();
                let overlaps = bx < ox + ow && ox < bx + bw && by < oy + oh && oy < by + bh;
                assert!(
                    !overlaps,
                    "item_bench must not overlap {:?}",
                    (ox, oy, ow, oh)
                );
            }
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

    #[test]
    fn anchored_projection_matches_16_9_and_scales_linearly_on_non_16_9_fullscreen() {
        let cal = HudCalibration::default();
        // Exact match with stretch to_pixel_rect on all 16:9 resolutions.
        for (w, h) in [(1280, 720), (1600, 900), (1920, 1080), (2560, 1440)] {
            for rect in [
                cal.stage,
                cal.gold,
                cal.level,
                cal.shop_slots[0],
                cal.shop_slots[2],
                cal.augment_slots[1],
            ] {
                assert_eq!(
                    rect.to_pixel_rect_anchored(w, h, HudAnchor::Center),
                    rect.to_pixel_rect(w, h)
                );
            }
            assert_eq!(
                cal.trait_panel
                    .to_pixel_rect_anchored(w, h, HudAnchor::Left),
                cal.trait_panel.to_pixel_rect(w, h)
            );
            assert_eq!(
                cal.inspect_panel
                    .to_pixel_rect_anchored(w, h, HudAnchor::Right),
                cal.inspect_panel.to_pixel_rect(w, h)
            );
        }

        // Ground truth on 4:3 (1024x768, scale = 768/1080 = 0.7111) and 16:10 (1440x900, scale = 900/1080 = 0.8333)
        let (x_lvl_43, y_lvl_43, w_lvl_43, _) = cal
            .level
            .to_pixel_rect_anchored(1024, 768, HudAnchor::Center)
            .unwrap();
        assert!(
            x_lvl_43.abs_diff(73) <= 2 && y_lvl_43.abs_diff(629) <= 2 && w_lvl_43.abs_diff(50) <= 2
        );
        let (x_s0_1610, _, w_s0_1610, _) = cal.shop_slots[0]
            .to_pixel_rect_anchored(1440, 900, HudAnchor::Center)
            .unwrap();
        assert!(x_s0_1610.abs_diff(383) <= 2 && w_s0_1610.abs_diff(122) <= 2);

        // 21:9 (2560x1080, scale = 1.0): centered HUD keeps 1080p widths and shifts right by +320px; left/right stay pinned to edges.
        let (x_s0_219, y_s0_219, w_s0_219, h_s0_219) = cal.shop_slots[0]
            .to_pixel_rect_anchored(2560, 1080, HudAnchor::Center)
            .unwrap();
        assert_eq!(
            (x_s0_219, y_s0_219, w_s0_219, h_s0_219),
            (876, 1039, 146, 29)
        );
        let (x_tr_219, _, w_tr_219, _) = cal
            .trait_panel
            .to_pixel_rect_anchored(2560, 1080, HudAnchor::Left)
            .unwrap();
        assert_eq!((x_tr_219, w_tr_219), (60, 200));
        let (x_ins_219, _, w_ins_219, _) = cal
            .inspect_panel
            .to_pixel_rect_anchored(2560, 1080, HudAnchor::Right)
            .unwrap();
        assert_eq!((x_ins_219, w_ins_219), (2320, 224));
    }
}
