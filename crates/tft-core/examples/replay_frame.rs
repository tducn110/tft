use anyhow::{Context, Result, bail};
use serde_json::json;
use std::{env, fs::File};
use tft_core::{
    HudCalibration, TftCatalog, TftOcrEngine, build_augment_slots, build_shop_slots,
    parse_inspected_unit, parse_trait_panel_text, scan_board_and_bench_cv,
};

// Analyze a saved local frame without a running game or any automated decisions.
fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let Some(frame_path) = args.next() else {
        bail!("Usage: replay_frame <capture.png> [calibration.json]");
    };
    let calibration_path = args.next();
    let calibration: HudCalibration = match &calibration_path {
        Some(path) => serde_json::from_reader(File::open(path).context("open calibration")?)
            .context("parse calibration")?,
        None => HudCalibration::default(),
    };
    if args.next().is_some() {
        bail!("Usage: replay_frame <capture.png> [calibration.json]");
    }
    calibration.validate().map_err(|e| anyhow::anyhow!("invalid calibration: {e}"))?;
    let frame = image::open(&frame_path).context("open capture")?.to_rgba8();
    if frame.width() < 64 || frame.height() < 64 {
        bail!("capture must be at least 64×64");
    }
    let aspect = f64::from(frame.width()) / f64::from(frame.height());
    if calibration_path.is_none() && (aspect / (16.0 / 9.0) - 1.0).abs() > 0.03 {
        bail!(
            "default calibration expects a full 16:9 frame; got {}×{}. Supply calibration.json for a different crop or layout.",
            frame.width(),
            frame.height()
        );
    }
    let catalog = TftCatalog::load_bundled()?;
    let engine = TftOcrEngine::new()?;
    let ocr = engine.scan_frame(&frame, &calibration)?;
    let (board, bench) = scan_board_and_bench_cv(&frame, &calibration);
    println!("{}", serde_json::to_string_pretty(&json!({
        "frame": { "width": frame.width(), "height": frame.height() },
        "round": ocr.round,
        "gold": ocr.gold,
        "level": ocr.level,
        "shop": build_shop_slots(&ocr.shop_texts, &catalog),
        "augments": build_augment_slots(&ocr.augment_texts, &catalog),
        "traits": parse_trait_panel_text(&ocr.trait_text, &catalog),
        "boardSlots": board,
        "benchSlots": bench,
        "inspectedUnit": parse_inspected_unit(&ocr.inspect_text, &catalog),
        "raw": {
            "stage": ocr.stage_text,
            "gold": ocr.gold_text,
            "level": ocr.level_text,
            "traits": ocr.trait_text,
            "inspect": ocr.inspect_text,
        },
        "ocrLatencyMs": ocr.latency_ms
    }))?);
    Ok(())
}
