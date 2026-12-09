use anyhow::{Context, Result, bail};
use serde_json::json;
use std::{env, fs::File, path::PathBuf};
use tft_core::{
    BoardIdentityContext, CoreObservations, DataSourceMode, HudCalibration, LiveGameState,
    MatchPhase, Observation, ObservationSource, TftCatalog, TftOcrEngine, VisualCalibrator,
    build_augment_slots, build_board_state_with_identity, build_shop_slots, classify_scene,
    parse_lobby_sidebar_text, save_anchor_templates, scan_board_and_bench_detailed,
    scan_item_bench_slots_cv, write_diagnostic_bundle,
};

// Analyze a saved local frame using the unified production pipeline (any fullscreen aspect ratio).
fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let Some(frame_path) = args.next() else {
        bail!(
            "Usage: replay_frame <capture.png> [calibration.json] [--dump-bundle <dir>] [--export-anchors <dir>]"
        );
    };
    let mut calibration_path: Option<PathBuf> = None;
    let mut dump_bundle_dir: Option<PathBuf> = None;
    let mut export_anchors_dir: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        if arg == "--dump-bundle" {
            let Some(dir) = args.next() else {
                bail!("--dump-bundle requires a directory path");
            };
            dump_bundle_dir = Some(PathBuf::from(dir));
        } else if arg == "--export-anchors" {
            let Some(dir) = args.next() else {
                bail!("--export-anchors requires a directory path");
            };
            export_anchors_dir = Some(PathBuf::from(dir));
        } else if calibration_path.is_none() {
            calibration_path = Some(PathBuf::from(arg));
        } else {
            bail!(
                "Usage: replay_frame <capture.png> [calibration.json] [--dump-bundle <dir>] [--export-anchors <dir>]"
            );
        }
    }

    let calibration: HudCalibration = match &calibration_path {
        Some(path) => serde_json::from_reader(File::open(path).context("open calibration")?)
            .context("parse calibration")?,
        None => HudCalibration::default(),
    };
    calibration
        .validate()
        .map_err(|e| anyhow::anyhow!("invalid calibration: {e}"))?;

    let frame = image::open(&frame_path).context("open capture")?.to_rgba8();
    if frame.width() < 64 || frame.height() < 64 {
        bail!("capture must be at least 64x64");
    }

    let layout = VisualCalibrator::default()
        .resolve(Some(&frame), (frame.width(), frame.height()), &calibration)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "failed to resolve layout for {}x{}",
                frame.width(),
                frame.height()
            )
        })?;

    if let Some(dir) = export_anchors_dir {
        let count = save_anchor_templates(&dir, &frame, &layout)?;
        eprintln!("Exported {count} anchor templates to {}", dir.display());
    }

    let catalog = TftCatalog::load_bundled()?;
    let engine = TftOcrEngine::new()?;
    let ocr = engine.scan_frame_resolved(&frame, &layout, true)?;
    let scan = scan_board_and_bench_detailed(&frame, &layout);
    let item_slots = scan_item_bench_slots_cv(&frame, &layout);
    let shop = build_shop_slots(&ocr.shop_texts, &catalog);
    let augments = build_augment_slots(&ocr.augment_texts, &catalog);
    let has_shop = shop.iter().any(|s| s.matched_champion.is_some());
    let scene = classify_scene(false, !augments.is_empty(), &scan, has_shop);

    let mut board = build_board_state_with_identity(
        scan.hexes,
        scan.bench,
        &ocr.trait_text,
        &ocr.inspect_text,
        &BoardIdentityContext {
            curr_shop: &shop,
            curr_gold: ocr.gold,
            board_scan_status: scan.scan_status,
            board_owner: scan.owner,
            unit_inspect_text: Some(&ocr.unit_inspect_text),
            ..Default::default()
        },
        &catalog,
    );
    board.item_bench_count = item_slots.len();
    board.item_bench_occupied_slots = item_slots;

    let sidebar_players = parse_lobby_sidebar_text(&ocr.inspect_text, &catalog);
    let observations = CoreObservations {
        round: ocr.round.map_or_else(
            || Observation::unknown(0, 1),
            |r| Observation::observed(r, ObservationSource::Ocr, None, 0, 1),
        ),
        gold: ocr.gold.map_or_else(
            || Observation::unknown(0, 1),
            |g| Observation::observed(g, ObservationSource::Ocr, None, 0, 1),
        ),
        hp: Observation::unknown(0, 1),
        level: ocr.level.map_or_else(
            || Observation::unknown(0, 1),
            |l| Observation::observed(l, ObservationSource::Ocr, None, 0, 1),
        ),
        xp: ocr.xp.map_or_else(
            || Observation::unknown(0, 1),
            |x| Observation::observed(x, ObservationSource::Ocr, None, 0, 1),
        ),
    };

    if let Some(dir) = dump_bundle_dir {
        let mut state = LiveGameState::disconnected();
        state.source = DataSourceMode::Live;
        state.connected = true;
        state.ocr_active = true;
        state.window_attached = true;
        state.window_size = Some((frame.width(), frame.height()));
        state.round = ocr.round.unwrap_or_default();
        state.gold = ocr.gold;
        state.level = ocr.level;
        state.xp_current = ocr.xp.map(|(c, _)| c);
        state.xp_needed = ocr.xp.map(|(_, n)| n);
        state.round_timer_secs = ocr.round_timer_secs;
        state.shop = shop.clone();
        state.augments = augments.clone();
        state.board = board.clone();
        state.ocr_latency_ms = ocr.latency_ms;
        state.session_id = 1;
        state.frame_id = 1;
        state.match_phase = MatchPhase::InMatch;
        state.scene = scene;
        state.observations = observations.clone();
        let written = write_diagnostic_bundle(&dir, &frame, &calibration, &layout, &ocr, &state)?;
        eprintln!("Wrote diagnostic bundle to {}", written.display());
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "frame": { "width": frame.width(), "height": frame.height() },
            "calibrationStatus": layout.status,
            "scene": scene,
            "observations": observations,
            "round": ocr.round,
            "gold": ocr.gold,
            "level": ocr.level,
            "xp": ocr.xp,
            "roundTimerSecs": ocr.round_timer_secs,
            "shop": shop,
            "augments": augments,
            "board": board,
            "sidebarPlayers": sidebar_players,
            "cacheHits": ocr.cache_hits,
            "cacheMisses": ocr.cache_misses,
            "raw": {
                "stage": ocr.stage_text,
                "gold": ocr.gold_text,
                "level": ocr.level_text,
                "xp": ocr.xp_text,
                "roundTimer": ocr.round_timer_text,
                "traits": ocr.trait_text,
                "inspect": ocr.inspect_text,
                "unitInspect": ocr.unit_inspect_text,
            },
            "ocrLatencyMs": ocr.latency_ms
        }))?
    );
    Ok(())
}
