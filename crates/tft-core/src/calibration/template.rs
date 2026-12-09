use super::*;

/// Template image for locating a stable UI anchor inside a predicted search window.
#[derive(Debug, Clone)]
pub struct AnchorTemplate {
    pub group: CalibrationGroup,
    pub name: String,
    pub expected_rect: NormalizedRect,
    pub anchor: HudAnchor,
    pub ref_height: u32,
    pub width: u32,
    pub height: u32,
    pub luma: Vec<u8>,
}

impl AnchorTemplate {
    pub fn from_rgba(
        group: CalibrationGroup,
        name: impl Into<String>,
        expected_rect: NormalizedRect,
        anchor: HudAnchor,
        crop: &RgbaImage,
    ) -> anyhow::Result<Self> {
        Self::from_rgba_at_height(group, name, expected_rect, anchor, 1080, crop)
    }

    pub fn from_rgba_at_height(
        group: CalibrationGroup,
        name: impl Into<String>,
        expected_rect: NormalizedRect,
        anchor: HudAnchor,
        ref_height: u32,
        crop: &RgbaImage,
    ) -> anyhow::Result<Self> {
        anyhow::ensure!(
            crop.width() >= 4 && crop.height() >= 4,
            "Anchor template must be at least 4x4"
        );
        anyhow::ensure!(ref_height >= 64, "Reference height must be >= 64");
        let luma = crop
            .pixels()
            .map(|p| {
                let [r, g, b, _] = p.0;
                (((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8) as u8
            })
            .collect();
        Ok(Self {
            group,
            name: name.into(),
            expected_rect,
            anchor,
            ref_height,
            width: crop.width(),
            height: crop.height(),
            luma,
        })
    }

    /// Resample template luma from `ref_height` to `target_height` using bilinear interpolation
    /// so 1080p anchor templates match cleanly on 720p, 900p, 1440p, and 4K frames.
    pub fn scale_template_luma(&self, target_height: u32) -> (u32, u32, Vec<u8>) {
        if target_height == self.ref_height || self.ref_height == 0 {
            return (self.width, self.height, self.luma.clone());
        }
        let scale = target_height as f32 / self.ref_height as f32;
        let tw = ((self.width as f32 * scale).round().max(4.0)) as u32;
        let th = ((self.height as f32 * scale).round().max(4.0)) as u32;
        let mut out = Vec::with_capacity((tw as usize) * (th as usize));
        let sw = self.width as usize;
        let sh = self.height as usize;

        for y in 0..th {
            let fy = ((y as f32 + 0.5) / scale - 0.5).clamp(0.0, (sh.saturating_sub(1)) as f32);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let wy = fy - y0 as f32;
            for x in 0..tw {
                let fx = ((x as f32 + 0.5) / scale - 0.5).clamp(0.0, (sw.saturating_sub(1)) as f32);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(sw - 1);
                let wx = fx - x0 as f32;
                let v00 = self.luma[y0 * sw + x0] as f32;
                let v10 = self.luma[y0 * sw + x1] as f32;
                let v01 = self.luma[y1 * sw + x0] as f32;
                let v11 = self.luma[y1 * sw + x1] as f32;
                let top = v00 + (v10 - v00) * wx;
                let bot = v01 + (v11 - v01) * wx;
                out.push((top + (bot - top) * wy).round().clamp(0.0, 255.0) as u8);
            }
        }
        (tw, th, out)
    }
}
