use anyhow::Result;
use image::{Rgba, RgbaImage, imageops};
use serde::Deserialize;
use serde_json::json;
use std::{env, path::PathBuf};
use tft_core::{
    AnchorTemplate, CalibrationGroup, CalibrationStatus, HudAnchor, HudCalibration, NormalizedRect,
    RoundInfo, TftCatalog, TftOcrEngine, VisualCalibrator, build_augment_slots, build_shop_slots,
    scan_board_and_bench_detailed,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LabeledSample {
    image: String,
    stage: Option<u8>,
    round: Option<u8>,
    gold: Option<u8>,
    level: Option<u8>,
}

fn project_centered_fixture(base: &RgbaImage, target_w: u32, target_h: u32) -> RgbaImage {
    if target_w == base.width() && target_h == base.height() {
        return base.clone();
    }
    let scale = target_h as f32 / base.height() as f32;
    let scaled_w = (base.width() as f32 * scale).round() as u32;
    let scaled = imageops::resize(base, scaled_w, target_h, imageops::FilterType::Triangle);
    let mut canvas = RgbaImage::from_pixel(target_w, target_h, Rgba([16, 20, 28, 255]));
    let x_offset = (target_w as i32 - scaled_w as i32) / 2;
    for y in 0..target_h {
        for x in 0..scaled_w {
            let dst_x = x as i32 + x_offset;
            if dst_x >= 0 && (dst_x as u32) < target_w {
                canvas.put_pixel(dst_x as u32, y, *scaled.get_pixel(x, y));
            }
        }
    }
    canvas
}

fn percentile_ms(sorted: &[u64], num: usize, den: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (sorted.len().saturating_sub(1) * num) / den;
    sorted[idx]
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut dataset_dir: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        if arg == "--dataset" {
            dataset_dir = args.next().map(PathBuf::from);
        }
    }

    let cal = HudCalibration::default();
    let catalog = TftCatalog::load_bundled()?;
    let engine = TftOcrEngine::new()?;

    let base_fixture =
        image::load_from_memory(include_bytes!("../tests/fixtures/hud_mock_1080p.png"))?.to_rgba8();

    // Extract 1080p stage & gold anchor templates from the reference fixture to measure multi-scale localization.
    let (sx, sy, sw, sh) = cal.stage.to_pixel_rect(1920, 1080).unwrap();
    let stage_crop = imageops::crop_imm(&base_fixture, sx, sy, sw, sh).to_image();
    let (gx, gy, gw, gh) = cal.gold.to_pixel_rect(1920, 1080).unwrap();
    let gold_crop = imageops::crop_imm(&base_fixture, gx, gy, gw, gh).to_image();
    let calibrator = VisualCalibrator::with_templates(vec![
        AnchorTemplate::from_rgba(
            CalibrationGroup::Stage,
            "stage",
            cal.stage,
            HudAnchor::Center,
            &stage_crop,
        )?,
        AnchorTemplate::from_rgba(
            CalibrationGroup::Economy,
            "gold",
            cal.gold,
            HudAnchor::Center,
            &gold_crop,
        )?,
    ]);

    let mut total_fields = 0usize;
    let mut correct_fields = 0usize;
    let mut unknown_fields = 0usize;
    let mut anchor_attempts = 0usize;
    let mut anchor_verified = 0usize;
    let mut cache_hits = 0usize;
    let mut cache_misses = 0usize;
    let mut latencies_ms: Vec<u64> = Vec::new();
    let mut resolution_reports = Vec::new();

    if let Some(dir) = dataset_dir {
        let labels_raw = std::fs::read_to_string(dir.join("labels.json"))?;
        let samples: Vec<LabeledSample> = serde_json::from_str(&labels_raw)?;
        for sample in samples {
            let img = image::open(dir.join(&sample.image))?.to_rgba8();
            let layout = calibrator
                .resolve(Some(&img), (img.width(), img.height()), &cal)
                .expect("layout");
            anchor_attempts += 1;
            if layout.status == CalibrationStatus::AnchorVerified {
                anchor_verified += 1;
            }
            engine.clear_cache();
            let cold = engine.scan_frame_resolved(&img, &layout, true)?;
            let warm = engine.scan_frame_resolved(&img, &layout, true)?;
            latencies_ms.push(cold.latency_ms);
            latencies_ms.push(warm.latency_ms);
            cache_hits += cold.cache_hits + warm.cache_hits;
            cache_misses += cold.cache_misses + warm.cache_misses;
            let _ = scan_board_and_bench_detailed(&img, &layout);

            if let (Some(es), Some(er)) = (sample.stage, sample.round) {
                total_fields += 1;
                if cold.round
                    == Some(RoundInfo {
                        stage: es,
                        round: er,
                    })
                {
                    correct_fields += 1;
                } else if cold.round.is_none() {
                    unknown_fields += 1;
                }
            }
            if let Some(eg) = sample.gold {
                total_fields += 1;
                if cold.gold == Some(eg) {
                    correct_fields += 1;
                } else if cold.gold.is_none() {
                    unknown_fields += 1;
                }
            }
            if let Some(el) = sample.level {
                total_fields += 1;
                if cold.level == Some(el) {
                    correct_fields += 1;
                } else if cold.level.is_none() {
                    unknown_fields += 1;
                }
            }
        }
    } else {
        for (w, h) in [
            (1024u32, 768u32),
            (1280, 720),
            (1440, 900),
            (1920, 1080),
            (2560, 1440),
            (2560, 1080),
        ] {
            let frame = project_centered_fixture(&base_fixture, w, h);
            let layout = calibrator
                .resolve(Some(&frame), (w, h), &cal)
                .expect("layout");
            anchor_attempts += 1;
            if layout.status == CalibrationStatus::AnchorVerified {
                anchor_verified += 1;
            }
            engine.clear_cache();
            let cold = engine.scan_frame_resolved(&frame, &layout, true)?;
            let warm = engine.scan_frame_resolved(&frame, &layout, true)?;
            latencies_ms.push(cold.latency_ms);
            latencies_ms.push(warm.latency_ms);
            cache_hits += cold.cache_hits + warm.cache_hits;
            cache_misses += cold.cache_misses + warm.cache_misses;

            let shop = build_shop_slots(&cold.shop_texts, &catalog);
            let augs = build_augment_slots(&cold.augment_texts, &catalog);
            let _ = scan_board_and_bench_detailed(&frame, &layout);

            // Evaluate 11 expected fields: round(3-2), gold(46), level(6), 5 shop names, 3 augment names
            let checks = [
                cold.round == Some(RoundInfo { stage: 3, round: 2 }),
                cold.gold == Some(46),
                cold.level == Some(6),
                shop[0].matched_champion.as_deref() == Some("Ahri"),
                shop[1].matched_champion.as_deref() == Some("K'Sante"),
                shop[2].matched_champion.as_deref() == Some("Leona"),
                shop[3].matched_champion.as_deref() == Some("Viego"),
                shop[4].matched_champion.as_deref() == Some("Vayne"),
                augs.first().and_then(|a| a.matched_augment.as_deref()) == Some("Túi Đồ Cỡ Đại"),
                augs.get(1).and_then(|a| a.matched_augment.as_deref()) == Some("Thợ Rèn Gậy II"),
                augs.get(2).and_then(|a| a.matched_augment.as_deref()) == Some("Xứng Đáng Chờ Đợi"),
            ];
            let unknowns = [
                cold.round.is_none(),
                cold.gold.is_none(),
                cold.level.is_none(),
                shop[0].matched_champion.is_none(),
                shop[1].matched_champion.is_none(),
                shop[2].matched_champion.is_none(),
                shop[3].matched_champion.is_none(),
                shop[4].matched_champion.is_none(),
                augs.first()
                    .and_then(|a| a.matched_augment.as_ref())
                    .is_none(),
                augs.get(1)
                    .and_then(|a| a.matched_augment.as_ref())
                    .is_none(),
                augs.get(2)
                    .and_then(|a| a.matched_augment.as_ref())
                    .is_none(),
            ];
            let res_correct = checks.iter().filter(|&&b| b).count();
            total_fields += checks.len();
            correct_fields += res_correct;
            unknown_fields += unknowns.iter().filter(|&&b| b).count();

            resolution_reports.push(json!({
                "resolution": format!("{w}x{h}"),
                "calibrationStatus": layout.status,
                "fieldAccuracy": res_correct as f64 / checks.len() as f64,
                "coldLatencyMs": cold.latency_ms,
                "warmLatencyMs": warm.latency_ms,
                "warmCacheHits": warm.cache_hits,
            }));
        }
    }

    latencies_ms.sort_unstable();
    let total_cache = (cache_hits + cache_misses).max(1);
    let _unused: NormalizedRect = cal.stage;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "anchorDetectionRate": anchor_verified as f64 / anchor_attempts.max(1) as f64,
            "fieldAccuracy": correct_fields as f64 / total_fields.max(1) as f64,
            "unknownRate": unknown_fields as f64 / total_fields.max(1) as f64,
            "cacheHitRate": cache_hits as f64 / total_cache as f64,
            "p50LatencyMs": percentile_ms(&latencies_ms, 50, 100),
            "p95LatencyMs": percentile_ms(&latencies_ms, 95, 100),
            "resolutions": resolution_reports,
        }))?
    );
    Ok(())
}
