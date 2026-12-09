use crate::coords::HudAnchor;
use crate::tuning::Tuning;
use crate::types::{HudCalibration, NormalizedRect};
use image::{RgbaImage, SubImage, imageops};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

mod calibrator;
mod layout;
mod matching;
mod store;
mod template;

pub use calibrator::{VisualCalibrator, is_usable_game_frame};
pub use layout::ResolvedLayout;
use matching::match_luma_ncc;
pub use matching::match_template_ncc;
pub use store::{load_anchor_templates, save_anchor_templates};
pub use template::AnchorTemplate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationGroup {
    Stage,
    Economy,
    Shop,
    Traits,
    Items,
    Opponents,
    UnitInspect,
    Board,
    Bench,
    Augments,
}

impl CalibrationGroup {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Economy => "economy",
            Self::Shop => "shop",
            Self::Traits => "traits",
            Self::Items => "items",
            Self::Opponents => "opponents",
            Self::UnitInspect => "unit_inspect",
            Self::Board => "board",
            Self::Bench => "bench",
            Self::Augments => "augments",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationStatus {
    #[default]
    PriorOnly,
    AnchorVerified,
    Degraded,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GroupCalibration {
    pub dx: f32,
    pub dy: f32,
    pub confidence: Option<f32>,
    pub matched: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn prior_layout_matches_anchored_projection_across_aspect_ratios() {
        let cal = HudCalibration::default();
        for (w, h) in [(1920, 1080), (1024, 768), (1440, 900), (2560, 1080)] {
            let layout = ResolvedLayout::from_prior((w, h), &cal).expect("valid layout");
            assert_eq!(layout.status, CalibrationStatus::PriorOnly);
            assert_eq!(
                layout.pixel_rect(layout.gold),
                cal.gold.to_pixel_rect_anchored(w, h, HudAnchor::Center)
            );
            assert_eq!(
                layout.pixel_rect(layout.trait_panel),
                cal.trait_panel
                    .to_pixel_rect_anchored(w, h, HudAnchor::Left)
            );
            assert_eq!(
                layout.pixel_rect(layout.inspect_panel),
                cal.inspect_panel
                    .to_pixel_rect_anchored(w, h, HudAnchor::Right)
            );
        }
    }

    #[test]
    fn visual_calibrator_localizes_shifted_anchor_and_falls_back_on_blank_frame() {
        let cal = HudCalibration::default();
        let anchor_rect =
            NormalizedRect::new(820.0 / 1920.0, 876.0 / 1080.0, 32.0 / 1920.0, 24.0 / 1080.0);
        let mut tpl_img = RgbaImage::from_pixel(32, 24, Rgba([20, 24, 30, 255]));
        for y in 4..20 {
            for x in 6..26 {
                let v = if (x + y) % 3 == 0 { 240 } else { 90 };
                tpl_img.put_pixel(x, y, Rgba([v, 195, 45, 255]));
            }
        }
        let tpl = AnchorTemplate::from_rgba(
            CalibrationGroup::Economy,
            "gold_coin",
            anchor_rect,
            HudAnchor::Center,
            &tpl_img,
        )
        .unwrap();
        let calibrator = VisualCalibrator::with_templates(vec![tpl]);

        // Shift the actual anchor by (+7, -5) px inside a 1920x1080 frame.
        let mut frame = RgbaImage::from_pixel(1920, 1080, Rgba([18, 22, 28, 255]));
        for y in 0..24 {
            for x in 0..32 {
                frame.put_pixel(820 + 7 + x, 876 - 5 + y, *tpl_img.get_pixel(x, y));
            }
        }

        let resolved = calibrator
            .resolve(Some(&frame), (1920, 1080), &cal)
            .expect("resolved");
        assert_eq!(resolved.status, CalibrationStatus::AnchorVerified);
        let prior_gold = cal
            .gold
            .to_pixel_rect_anchored(1920, 1080, HudAnchor::Center)
            .unwrap();
        let resolved_gold = resolved.pixel_rect(resolved.gold).unwrap();
        assert_eq!(resolved_gold.0 as i32 - prior_gold.0 as i32, 7);
        assert_eq!(resolved_gold.1 as i32 - prior_gold.1 as i32, -5);

        // Blank frame must degrade gracefully without shifting gold ROI.
        let blank = RgbaImage::from_pixel(1920, 1080, Rgba([18, 22, 28, 255]));
        let degraded = calibrator
            .resolve(Some(&blank), (1920, 1080), &cal)
            .expect("degraded");
        assert_eq!(degraded.status, CalibrationStatus::Degraded);
        assert_eq!(degraded.pixel_rect(degraded.gold).unwrap(), prior_gold);
    }

    #[test]
    fn multi_scale_template_expanded_search_and_disk_roundtrip_work() {
        let cal = HudCalibration::default();
        let anchor_rect =
            NormalizedRect::new(820.0 / 1920.0, 876.0 / 1080.0, 32.0 / 1920.0, 24.0 / 1080.0);
        let mut tpl_1080 = RgbaImage::from_pixel(32, 24, Rgba([20, 24, 30, 255]));
        for y in 4..20 {
            for x in 6..26 {
                let v = if (x * 2 + y) % 3 == 0 { 242 } else { 75 };
                tpl_1080.put_pixel(x, y, Rgba([v, 195, 45, 255]));
            }
        }
        let tpl = AnchorTemplate::from_rgba(
            CalibrationGroup::Economy,
            "gold_coin",
            anchor_rect,
            HudAnchor::Center,
            &tpl_1080,
        )
        .unwrap();
        let calibrator = VisualCalibrator::with_templates(vec![tpl]);

        // 1. Expanded search (+34px > default 24px margin, within 48px expanded margin) on 1080p.
        let mut shifted_1080 = RgbaImage::from_pixel(1920, 1080, Rgba([18, 22, 28, 255]));
        for y in 0..24 {
            for x in 0..32 {
                shifted_1080.put_pixel(820 + 34 + x, 876 + y, *tpl_1080.get_pixel(x, y));
            }
        }
        let resolved_big = calibrator
            .resolve(Some(&shifted_1080), (1920, 1080), &cal)
            .expect("expanded match");
        assert_eq!(resolved_big.status, CalibrationStatus::AnchorVerified);
        assert_eq!(
            resolved_big.pixel_rect(resolved_big.gold).unwrap().0 as i32
                - cal
                    .gold
                    .to_pixel_rect_anchored(1920, 1080, HudAnchor::Center)
                    .unwrap()
                    .0 as i32,
            34
        );

        // 2. Multi-scale matching: 1080p template scales automatically to 1280x720 and 2560x1440.
        for (w, h) in [(1280u32, 720u32), (2560u32, 1440u32)] {
            let mut scaled_frame = RgbaImage::from_pixel(w, h, Rgba([18, 22, 28, 255]));
            let (exp_x, exp_y, sw, sh) = anchor_rect
                .to_pixel_rect_anchored(w, h, HudAnchor::Center)
                .unwrap();
            let scaled_tpl = imageops::resize(&tpl_1080, sw, sh, imageops::FilterType::Triangle);
            let dx = if w == 1280 { 4 } else { -6 };
            for y in 0..sh {
                for x in 0..sw {
                    scaled_frame.put_pixel(
                        (exp_x as i32 + dx) as u32 + x,
                        exp_y + y,
                        *scaled_tpl.get_pixel(x, y),
                    );
                }
            }
            let res = calibrator
                .resolve(Some(&scaled_frame), (w, h), &cal)
                .unwrap();
            assert_eq!(res.status, CalibrationStatus::AnchorVerified, "{w}x{h}");
            let prior_g = cal
                .gold
                .to_pixel_rect_anchored(w, h, HudAnchor::Center)
                .unwrap();
            let res_g = res.pixel_rect(res.gold).unwrap();
            assert!(
                (res_g.0 as i32 - prior_g.0 as i32 - dx).abs() <= 1,
                "{w}x{h}"
            );
        }

        // 3. Save/load anchor templates roundtrip.
        let dir = std::env::temp_dir().join(format!("tft_anchors_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let frame =
            image::load_from_memory(include_bytes!("../../tests/fixtures/hud_mock_1080p.png"))
                .unwrap()
                .to_rgba8();
        let layout = ResolvedLayout::from_prior((1920, 1080), &cal).unwrap();
        let saved = save_anchor_templates(&dir, &frame, &layout).expect("save anchors");
        assert_eq!(saved, 4);
        let loaded = load_anchor_templates(&dir);
        assert_eq!(loaded.len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn usable_frame_guard_and_locked_layout_prevent_recalibration_jitter() {
        let black = RgbaImage::from_pixel(1280, 720, Rgba([4, 4, 4, 255]));
        assert!(!is_usable_game_frame(&black, &Tuning::default()));
        let uniform = RgbaImage::from_pixel(1280, 720, Rgba([60, 70, 80, 255]));
        assert!(!is_usable_game_frame(&uniform, &Tuning::default()));
        let tiny = RgbaImage::from_pixel(160, 120, Rgba([220, 220, 220, 255]));
        assert!(!is_usable_game_frame(&tiny, &Tuning::default()));

        let fixture =
            image::load_from_memory(include_bytes!("../../tests/fixtures/hud_mock_1080p.png"))
                .unwrap()
                .to_rgba8();
        assert!(is_usable_game_frame(&fixture, &Tuning::default()));

        let cal = HudCalibration::default();
        let (gx, gy, gw, gh) = cal.gold.to_pixel_rect(1920, 1080).unwrap();
        let gold_crop = imageops::crop_imm(&fixture, gx, gy, gw, gh).to_image();
        let tpl = AnchorTemplate::from_rgba(
            CalibrationGroup::Economy,
            "gold",
            cal.gold,
            HudAnchor::Center,
            &gold_crop,
        )
        .unwrap();
        let calibrator = VisualCalibrator::with_templates(vec![tpl]);

        let mut locked: Option<ResolvedLayout> = None;
        let first = calibrator
            .resolve_locked(&mut locked, Some(&fixture), (1920, 1080), &cal, false)
            .unwrap();
        assert_eq!(first.status, CalibrationStatus::AnchorVerified);

        // Passing a blank/occluded frame at same resolution preserves the locked AnchorVerified layout.
        let blank_1080 = RgbaImage::from_pixel(1920, 1080, Rgba([0, 0, 0, 255]));
        let kept = calibrator
            .resolve_locked(&mut locked, Some(&blank_1080), (1920, 1080), &cal, false)
            .unwrap();
        assert_eq!(kept, first);

        // Forced recalibration on a blank frame drops to Degraded and does NOT overwrite the verified lock;
        // changing resolution resets to match the new dimensions.
        let kept_forced = calibrator
            .resolve_locked(&mut locked, Some(&blank_1080), (1920, 1080), &cal, true)
            .unwrap();
        assert_eq!(kept_forced, first);

        let resized = calibrator
            .resolve_locked(&mut locked, Some(&black), (1280, 720), &cal, false)
            .unwrap();
        assert_eq!(resized.window_size, (1280, 720));
        assert_eq!(resized.status, CalibrationStatus::Degraded);
    }

    #[test]
    fn frame_guard_thresholds_follow_tuning() {
        // Dim but structured frame (peak luma 40, contrast 30): usable by default, rejected by a stricter guard.
        let mut dim = RgbaImage::from_pixel(640, 360, Rgba([10, 10, 10, 255]));
        for y in 100..200 {
            for x in 100..300 {
                dim.put_pixel(x, y, Rgba([40, 40, 40, 255]));
            }
        }
        assert!(is_usable_game_frame(&dim, &Tuning::default()));
        let strict_peak = Tuning {
            frame_min_peak_luma: 60,
            ..Tuning::default()
        };
        assert!(!is_usable_game_frame(&dim, &strict_peak));
        let strict_contrast = Tuning {
            frame_min_contrast: 40,
            ..Tuning::default()
        };
        assert!(!is_usable_game_frame(&dim, &strict_contrast));
    }
}
