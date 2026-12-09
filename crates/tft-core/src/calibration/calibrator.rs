use super::*;

/// Visual calibration engine: combines linear height-anchored projection (prior) with
/// bounded per-group NCC anchor matching when anchor templates are registered.
#[derive(Debug, Clone)]
pub struct VisualCalibrator {
    pub templates: Vec<AnchorTemplate>,
    pub search_margin_px: u32,
    pub min_confidence: f32,
}

impl Default for VisualCalibrator {
    fn default() -> Self {
        Self {
            templates: Vec::new(),
            search_margin_px: 24,
            min_confidence: 0.72,
        }
    }
}

impl VisualCalibrator {
    pub fn with_templates(templates: Vec<AnchorTemplate>) -> Self {
        Self {
            templates,
            ..Default::default()
        }
    }

    pub fn resolve(
        &self,
        frame: Option<&RgbaImage>,
        window_size: (u32, u32),
        cal: &HudCalibration,
    ) -> Option<ResolvedLayout> {
        let mut layout = ResolvedLayout::from_prior(window_size, cal)?;
        let Some(img) = frame else {
            return Some(layout);
        };
        if self.templates.is_empty()
            || img.width() != window_size.0
            || img.height() != window_size.1
        {
            return Some(layout);
        }

        let mut any_matched = false;
        let mut any_failed = false;

        for tpl in &self.templates {
            let Some((exp_x, exp_y, _, _)) = tpl
                .expected_rect
                .adjusted(cal)
                .and_then(|r| r.to_pixel_rect_anchored(img.width(), img.height(), tpl.anchor))
            else {
                any_failed = true;
                continue;
            };
            let (tw, th, scaled_luma) = tpl.scale_template_luma(img.height());
            let run_search = |margin: u32| -> Option<(u32, u32, f32)> {
                let sx = exp_x.saturating_sub(margin);
                let sy = exp_y.saturating_sub(margin);
                let ex = (exp_x + tw + margin).min(img.width());
                let ey = (exp_y + th + margin).min(img.height());
                if ex <= sx || ey <= sy {
                    return None;
                }
                match_luma_ncc(img, (sx, sy, ex - sx, ey - sy), tw, th, &scaled_luma)
            };

            let mut best = run_search(self.search_margin_px);
            if best.is_none_or(|(_, _, s)| s < self.min_confidence) {
                if let Some(expanded) = run_search(self.search_margin_px.saturating_mul(2)) {
                    if best.is_none_or(|(_, _, s)| expanded.2 > s) {
                        best = Some(expanded);
                    }
                }
            }

            if let Some((found_x, found_y, score)) = best {
                let matched = score >= self.min_confidence;
                let dx_px = found_x as i32 - exp_x as i32;
                let dy_px = found_y as i32 - exp_y as i32;
                let dx = dx_px as f32 / img.width() as f32;
                let dy = dy_px as f32 / img.height() as f32;
                let entry = GroupCalibration {
                    dx: if matched { dx } else { 0.0 },
                    dy: if matched { dy } else { 0.0 },
                    confidence: Some(score),
                    matched,
                };
                let key = tpl.group.as_key().to_string();
                let should_replace = layout
                    .group_offsets
                    .get(&key)
                    .is_none_or(|prev| score > prev.confidence.unwrap_or(-1.0));
                if should_replace {
                    layout.group_offsets.insert(key, entry);
                }
                if matched {
                    any_matched = true;
                } else {
                    any_failed = true;
                }
            } else {
                any_failed = true;
                layout
                    .group_offsets
                    .entry(tpl.group.as_key().to_string())
                    .or_insert(GroupCalibration {
                        dx: 0.0,
                        dy: 0.0,
                        confidence: None,
                        matched: false,
                    });
            }
        }

        // Apply winning per-group offsets after selecting best template per group.
        let offsets: Vec<(CalibrationGroup, GroupCalibration)> = self
            .templates
            .iter()
            .filter_map(|t| {
                layout
                    .group_offsets
                    .get(t.group.as_key())
                    .copied()
                    .map(|g| (t.group, g))
            })
            .collect();
        let mut applied_groups = std::collections::BTreeSet::new();
        for (group, off) in offsets {
            if off.matched && applied_groups.insert(group) {
                layout.shift_group(group, off.dx, off.dy);
            }
        }

        layout.status = if any_matched && !any_failed {
            CalibrationStatus::AnchorVerified
        } else if any_failed {
            CalibrationStatus::Degraded
        } else {
            CalibrationStatus::PriorOnly
        };
        Some(layout)
    }

    /// Lock verified layout coordinates per window resolution so combat animations or
    /// brief occlusions do not cause ROI jitter or redundant template matching every tick.
    pub fn resolve_locked(
        &self,
        locked: &mut Option<ResolvedLayout>,
        frame: Option<&RgbaImage>,
        window_size: (u32, u32),
        cal: &HudCalibration,
        force_recalibrate: bool,
    ) -> Option<ResolvedLayout> {
        if !force_recalibrate {
            if let Some(prev) = locked.as_ref() {
                if prev.window_size == window_size
                    && (prev.status == CalibrationStatus::AnchorVerified
                        || self.templates.is_empty())
                {
                    return Some(prev.clone());
                }
            }
        }
        let next = self.resolve(frame, window_size, cal)?;
        if next.status == CalibrationStatus::Degraded {
            if let Some(prev) = locked.as_ref() {
                if prev.window_size == window_size
                    && prev.status == CalibrationStatus::AnchorVerified
                {
                    return Some(prev.clone());
                }
            }
        }
        *locked = Some(next.clone());
        Some(next)
    }
}

/// Fast subsampled check rejecting black/loading/transition screens before running CV or OCR.
pub fn is_usable_game_frame(frame: &RgbaImage, tuning: &Tuning) -> bool {
    let w = frame.width();
    let h = frame.height();
    if w < 320 || h < 200 {
        return false;
    }
    let step_x = (w / 128).max(1);
    let step_y = (h / 72).max(1);
    let mut min_luma = u8::MAX;
    let mut max_luma = 0u8;
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let [r, g, b, _] = frame.get_pixel(x, y).0;
            let luma = (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as u8;
            min_luma = min_luma.min(luma);
            max_luma = max_luma.max(luma);
            x += step_x;
        }
        y += step_y;
    }
    max_luma >= tuning.frame_min_peak_luma
        && max_luma.saturating_sub(min_luma) >= tuning.frame_min_contrast
}
