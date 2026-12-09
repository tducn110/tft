use crate::calibration::ResolvedLayout;
use crate::observation::CoreObservations;
use crate::ocr::HudOcrResult;
use crate::types::{HudCalibration, LiveGameState, NormalizedRect};
use image::{Rgba, RgbaImage};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecognitionReport<'a> {
    pub stage_text: &'a str,
    pub gold_text: &'a str,
    pub level_text: &'a str,
    pub trait_text: &'a str,
    pub inspect_text: &'a str,
    pub unit_inspect_text: &'a str,
    pub shop_texts: &'a [String; 5],
    pub augment_texts: &'a [String; 3],
    pub inferred_regions: usize,
    pub ocr_latency_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport<'a> {
    pub calibration_status: crate::calibration::CalibrationStatus,
    pub match_phase: crate::observation::MatchPhase,
    pub scene: crate::observation::SceneKind,
    pub board_scan_status: crate::observation::BoardScanStatus,
    pub board_owner: crate::observation::BoardOwner,
    pub observations: &'a CoreObservations,
}

fn draw_rect_outline(img: &mut RgbaImage, rect: (u32, u32, u32, u32), color: Rgba<u8>) {
    let (rx, ry, rw, rh) = rect;
    let img_w = img.width();
    let img_h = img.height();
    if rw == 0 || rh == 0 || rx >= img_w || ry >= img_h {
        return;
    }
    let x1 = (rx + rw).min(img_w);
    let y1 = (ry + rh).min(img_h);
    for t in 0..2u32 {
        let top = (ry + t).min(y1.saturating_sub(1));
        let bot = y1.saturating_sub(1 + t).max(ry);
        for x in rx..x1 {
            img.put_pixel(x, top, color);
            img.put_pixel(x, bot, color);
        }
        let left = (rx + t).min(x1.saturating_sub(1));
        let right = x1.saturating_sub(1 + t).max(rx);
        for y in ry..y1 {
            img.put_pixel(left, y, color);
            img.put_pixel(right, y, color);
        }
    }
}

fn render_debug_frame(frame: &RgbaImage, layout: &ResolvedLayout) -> RgbaImage {
    let mut debug = frame.clone();
    let mut draw = |r: NormalizedRect, color: Rgba<u8>| {
        if let Some(px) = layout.pixel_rect(r) {
            draw_rect_outline(&mut debug, px, color);
        }
    };
    draw(layout.stage, Rgba([82, 119, 155, 255]));
    draw(layout.gold, Rgba([225, 170, 48, 255]));
    draw(layout.level, Rgba([240, 240, 240, 255]));
    draw(layout.xp, Rgba([160, 200, 255, 255]));
    draw(layout.round_timer, Rgba([120, 220, 180, 255]));
    draw(layout.trait_panel, Rgba([71, 165, 108, 255]));
    draw(layout.inspect_panel, Rgba([184, 32, 53, 255]));
    draw(layout.unit_inspect_panel, Rgba([220, 96, 128, 255]));
    for r in layout.shop_slots {
        draw(r, Rgba([71, 165, 108, 255]));
    }
    for r in layout.augment_slots {
        draw(r, Rgba([184, 32, 53, 255]));
    }
    for r in layout.board_hexes {
        draw(r, Rgba([210, 145, 50, 255]));
    }
    for r in layout.bench_slots {
        draw(r, Rgba([120, 175, 220, 255]));
    }
    for r in layout.item_bench_slots {
        draw(r, Rgba([90, 140, 210, 255]));
    }
    debug
}

fn write_json<T: Serialize>(path: &Path, val: &T) -> anyhow::Result<()> {
    let text = serde_json::to_string_pretty(val)?;
    std::fs::write(path, text)?;
    Ok(())
}

/// Write a complete end-to-end diagnostic evidence bundle under
/// `<base_dir>/session-<session_id>/frame-<frame_id>/` containing raw/debug PNGs,
/// all cropped ROIs, calibration, recognition, validation, game-state, and performance JSONs.
pub fn write_diagnostic_bundle(
    base_dir: &Path,
    frame: &RgbaImage,
    cal: &HudCalibration,
    layout: &ResolvedLayout,
    ocr: &HudOcrResult,
    state: &LiveGameState,
) -> anyhow::Result<PathBuf> {
    let dir = base_dir
        .join(format!("session-{:03}", state.session_id.max(1)))
        .join(format!("frame-{:06}", state.frame_id.max(1)));
    let crops_dir = dir.join("crops");
    std::fs::create_dir_all(&crops_dir)?;

    frame.save(dir.join("raw-frame.png"))?;
    render_debug_frame(frame, layout).save(dir.join("debug-frame.png"))?;
    write_json(&dir.join("calibration.json"), cal)?;
    write_json(&dir.join("roi-map.json"), layout)?;

    let save_crop = |name: &str, rect: NormalizedRect| -> anyhow::Result<()> {
        if let Some(crop) = layout.crop(frame, rect) {
            crop.save(crops_dir.join(name))?;
        }
        Ok(())
    };
    save_crop("stage.png", layout.stage)?;
    save_crop("gold.png", layout.gold)?;
    save_crop("level.png", layout.level)?;
    save_crop("xp.png", layout.xp)?;
    save_crop("round-timer.png", layout.round_timer)?;
    save_crop("traits.png", layout.trait_panel)?;
    save_crop("inspect.png", layout.inspect_panel)?;
    save_crop("unit-inspect.png", layout.unit_inspect_panel)?;
    for (idx, rect) in layout.shop_slots.iter().enumerate() {
        save_crop(&format!("shop-{:02}.png", idx + 1), *rect)?;
    }
    for (idx, rect) in layout.augment_slots.iter().enumerate() {
        save_crop(&format!("aug-{:02}.png", idx + 1), *rect)?;
    }

    let recognition = RecognitionReport {
        stage_text: &ocr.stage_text,
        gold_text: &ocr.gold_text,
        level_text: &ocr.level_text,
        trait_text: &ocr.trait_text,
        inspect_text: &ocr.inspect_text,
        unit_inspect_text: &ocr.unit_inspect_text,
        shop_texts: &ocr.shop_texts,
        augment_texts: &ocr.augment_texts,
        inferred_regions: ocr.inferred_regions,
        ocr_latency_ms: ocr.latency_ms,
    };
    write_json(&dir.join("recognition.json"), &recognition)?;

    let validation = ValidationReport {
        calibration_status: layout.status,
        match_phase: state.match_phase,
        scene: state.scene,
        board_scan_status: state.board.scan_status,
        board_owner: state.board.owner,
        observations: &state.observations,
    };
    write_json(&dir.join("validation.json"), &validation)?;
    write_json(&dir.join("game-state.json"), state)?;
    write_json(&dir.join("performance.json"), &state.performance)?;

    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_bundle_writes_all_expected_artifacts_and_crops() {
        let frame = image::load_from_memory(include_bytes!("../tests/fixtures/hud_mock_1080p.png"))
            .expect("load fixture")
            .to_rgba8();
        let cal = HudCalibration::default();
        let layout = ResolvedLayout::from_prior((frame.width(), frame.height()), &cal).unwrap();
        let ocr = HudOcrResult::default();
        let mut state = LiveGameState::disconnected();
        state.session_id = 7;
        state.frame_id = 42;

        let base = std::env::temp_dir().join(format!("tft_diag_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let bundle = write_diagnostic_bundle(&base, &frame, &cal, &layout, &ocr, &state)
            .expect("write diagnostic bundle");

        assert!(bundle.ends_with("session-007/frame-000042"));
        for rel in [
            "raw-frame.png",
            "debug-frame.png",
            "calibration.json",
            "roi-map.json",
            "recognition.json",
            "validation.json",
            "game-state.json",
            "performance.json",
            "crops/stage.png",
            "crops/gold.png",
            "crops/level.png",
            "crops/traits.png",
            "crops/inspect.png",
            "crops/unit-inspect.png",
            "crops/shop-01.png",
            "crops/shop-05.png",
            "crops/aug-01.png",
            "crops/aug-03.png",
        ] {
            let p = bundle.join(rel);
            assert!(p.exists(), "missing diagnostic artifact {}", p.display());
            assert!(std::fs::metadata(&p).unwrap().len() > 0);
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
