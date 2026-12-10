use super::*;

/// Single source of truth for resolved ROI coordinates in `[0.0, 1.0]` viewport space.
/// Both backend OCR/CV cropping and frontend Spatial HUD rendering consume this struct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedLayout {
    pub window_size: (u32, u32),
    pub status: CalibrationStatus,
    #[serde(default)]
    pub group_offsets: BTreeMap<String, GroupCalibration>,
    pub stage: NormalizedRect,
    pub gold: NormalizedRect,
    pub level: NormalizedRect,
    pub xp: NormalizedRect,
    pub round_timer: NormalizedRect,
    pub trait_panel: NormalizedRect,
    pub inspect_panel: NormalizedRect,
    pub unit_inspect_panel: NormalizedRect,
    pub shop_slots: [NormalizedRect; 5],
    pub augment_slots: [NormalizedRect; 3],
    pub board_hexes: [NormalizedRect; 28],
    pub bench_slots: [NormalizedRect; 9],
    pub item_bench_slots: [NormalizedRect; 10],
}

impl ResolvedLayout {
    pub fn from_prior(window_size: (u32, u32), cal: &HudCalibration) -> Option<Self> {
        let (w, h) = window_size;
        if w < 16 || h < 16 || cal.validate().is_err() {
            return None;
        }
        let project = |rect: NormalizedRect, anchor: HudAnchor| -> Option<NormalizedRect> {
            rect.adjusted(cal)?.to_normalized_anchored(w, h, anchor)
        };
        let shop_slots = [
            project(cal.shop_slots[0], HudAnchor::Center)?,
            project(cal.shop_slots[1], HudAnchor::Center)?,
            project(cal.shop_slots[2], HudAnchor::Center)?,
            project(cal.shop_slots[3], HudAnchor::Center)?,
            project(cal.shop_slots[4], HudAnchor::Center)?,
        ];
        let augment_slots = [
            project(cal.augment_slots[0], HudAnchor::Center)?,
            project(cal.augment_slots[1], HudAnchor::Center)?,
            project(cal.augment_slots[2], HudAnchor::Center)?,
        ];
        let mut board_hexes = [cal.board_hexes[0]; 28];
        for (i, dst) in board_hexes.iter_mut().enumerate() {
            *dst = project(cal.board_hexes[i], HudAnchor::Center)?;
        }
        let mut bench_slots = [cal.bench_slots[0]; 9];
        for (i, dst) in bench_slots.iter_mut().enumerate() {
            *dst = project(cal.bench_slots[i], HudAnchor::Center)?;
        }
        let mut item_bench_slots = [cal.item_bench_slots[0]; 10];
        for (i, dst) in item_bench_slots.iter_mut().enumerate() {
            *dst = project(cal.item_bench_slots[i], HudAnchor::Left)?; // item column is pinned to the left screen edge
        }

        Some(Self {
            window_size,
            status: CalibrationStatus::PriorOnly,
            group_offsets: BTreeMap::new(),
            stage: project(cal.stage, HudAnchor::Center)?,
            gold: project(cal.gold, HudAnchor::Center)?,
            level: project(cal.level, HudAnchor::Center)?,
            xp: project(cal.xp, HudAnchor::Center)?,
            round_timer: project(cal.round_timer, HudAnchor::Center)?,
            trait_panel: project(cal.trait_panel, HudAnchor::Left)?,
            inspect_panel: project(cal.inspect_panel, HudAnchor::Right)?,
            unit_inspect_panel: project(cal.unit_inspect_panel, HudAnchor::Right)?,
            shop_slots,
            augment_slots,
            board_hexes,
            bench_slots,
            item_bench_slots,
        })
    }

    pub fn pixel_rect(&self, rect: NormalizedRect) -> Option<(u32, u32, u32, u32)> {
        rect.to_pixel_rect(self.window_size.0, self.window_size.1)
    }

    pub fn crop(&self, frame: &RgbaImage, rect: NormalizedRect) -> Option<RgbaImage> {
        self.view(frame, rect).map(|v| v.to_image())
    }

    /// Zero-copy borrowed ROI view inside `frame` (avoids cloning pixel buffers in CV & hash checks).
    pub fn view<'a>(
        &self,
        frame: &'a RgbaImage,
        rect: NormalizedRect,
    ) -> Option<SubImage<&'a RgbaImage>> {
        let (x, y, w, h) = rect.to_pixel_rect(frame.width(), frame.height())?;
        Some(imageops::crop_imm(frame, x, y, w, h))
    }

    /// Copy with the bottom HUD bar (gold/level/xp + shop) moved by `px_1080` pixels at 1080p scale.
    pub fn with_bottom_dx_px(&self, px_1080: i32) -> Self {
        let mut out = self.clone();
        if px_1080 != 0 {
            let (w, h) = self.window_size;
            let dx = px_1080 as f32 * (h as f32 / 1080.0) / w as f32;
            out.shift_group(CalibrationGroup::Economy, dx, 0.0);
            out.shift_group(CalibrationGroup::Shop, dx, 0.0);
        }
        out
    }

    pub(super) fn shift_group(&mut self, group: CalibrationGroup, dx: f32, dy: f32) {
        let shift = |r: &mut NormalizedRect| {
            r.x = (r.x + dx).clamp(0.0, (1.0 - r.w).max(0.0));
            r.y = (r.y + dy).clamp(0.0, (1.0 - r.h).max(0.0));
        };
        match group {
            CalibrationGroup::Stage => {
                shift(&mut self.stage);
                shift(&mut self.round_timer);
            }
            CalibrationGroup::Economy => {
                shift(&mut self.gold);
                shift(&mut self.level);
                shift(&mut self.xp);
            }
            CalibrationGroup::Shop => {
                for r in &mut self.shop_slots {
                    shift(r);
                }
            }
            CalibrationGroup::Traits => shift(&mut self.trait_panel),
            CalibrationGroup::Items => {
                for r in &mut self.item_bench_slots {
                    shift(r);
                }
            }
            CalibrationGroup::Opponents => shift(&mut self.inspect_panel),
            CalibrationGroup::UnitInspect => shift(&mut self.unit_inspect_panel),
            CalibrationGroup::Board => {
                for r in &mut self.board_hexes {
                    shift(r);
                }
            }
            CalibrationGroup::Bench => {
                for r in &mut self.bench_slots {
                    shift(r);
                }
            }
            CalibrationGroup::Augments => {
                for r in &mut self.augment_slots {
                    shift(r);
                }
            }
        }
    }
}
