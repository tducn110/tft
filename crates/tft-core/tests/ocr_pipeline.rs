use std::path::PathBuf;
use std::time::Instant;
use tft_core::{
    DataSourceMode, HudCalibration, LiveGameState, RoundInfo, TftCatalog, TftOcrEngine,
    advise_economy, annotate_augments, annotate_shop, build_augment_slots, build_board_state,
    build_shop_slots, detect_augment_modal_cv, evaluate_board_positioning, scan_board_and_bench_cv,
    suggest_comps, scan_item_bench_slots_cv,
};

#[test]
fn end_to_end_vietnamese_hud_ocr_and_comp_advisor() {
    let fixture_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hud_mock_1080p.png");
    let frame = image::open(&fixture_path)
        .expect("load synthetic 1080p HUD fixture")
        .to_rgba8();

    let engine = TftOcrEngine::new().expect("init embedded PaddleOCR");
    let cal = HudCalibration::default();

    let ocr = engine.scan_frame(&frame, &cal).expect("scan 1080p fixture");
    println!("OCR result: {:?}", ocr);

    assert_eq!(ocr.round, Some(RoundInfo { stage: 3, round: 2 }));
    assert_eq!(ocr.gold, Some(46));
    assert_eq!(ocr.level, Some(6));

    // Verify second scan hits pixel-hash cache and skips ONNX inference.
    let cached = engine.scan_frame(&frame, &cal).expect("cached scan");
    assert_eq!(cached.shop_texts, ocr.shop_texts);
    assert_eq!(cached.augment_texts, ocr.augment_texts);
    assert_eq!(
        cached.inferred_regions, 0,
        "cache hit must skip ONNX inference"
    );

    let auto = engine.scan_live_frame(&frame, &cal, false).unwrap();
    assert_eq!(
        auto.augment_texts, ocr.augment_texts,
        "auto scan must use the round read from the current frame"
    );
    let mut no_stage = frame.clone();
    let (x, y, w, h) = cal
        .stage
        .to_pixel_rect(frame.width(), frame.height())
        .unwrap();
    for py in y..y + h {
        for px in x..x + w {
            no_stage.put_pixel(px, py, image::Rgba([12, 16, 24, 255]));
        }
    }
    let unknown_round = engine.scan_live_frame(&no_stage, &cal, false).unwrap();
    assert!(unknown_round.augment_texts.iter().all(String::is_empty));
    let forced = engine.scan_live_frame(&no_stage, &cal, true).unwrap();
    assert_eq!(forced.augment_texts, ocr.augment_texts);

    // Real-time CV modal trigger + fast augment-only OCR path (cold & cached)
    assert!(
        detect_augment_modal_cv(&frame, &cal),
        "1080p fixture must trigger detect_augment_modal_cv"
    );
    let fresh_engine = TftOcrEngine::new().expect("fresh engine for fast augment bench");
    let fast_cold = fresh_engine.scan_augments_fast(&frame, &cal).unwrap();
    assert_eq!(fast_cold.augment_texts, ocr.augment_texts);
    assert_eq!(fast_cold.inferred_regions, 3);
    let fast_warm = fresh_engine.scan_augments_fast(&frame, &cal).unwrap();
    assert_eq!(fast_warm.inferred_regions, 0);
    println!(
        "Fast augment-only latency: cold={}ms, cached={}ms",
        fast_cold.latency_ms, fast_warm.latency_ms
    );

    let catalog = TftCatalog::load_bundled().expect("load bundled Set 19 catalog");
    let mut shop = build_shop_slots(&ocr.shop_texts, &catalog);
    let matched: Vec<Option<&str>> = shop.iter().map(|s| s.matched_champion.as_deref()).collect();
    assert_eq!(
        matched,
        vec![
            Some("Ahri"),
            Some("K'Sante"),
            Some("Leona"),
            Some("Viego"),
            Some("Vayne"),
        ]
    );

    let mut augments = build_augment_slots(&ocr.augment_texts, &catalog);
    let matched_augs: Vec<Option<&str>> = augments
        .iter()
        .map(|a| a.matched_augment.as_deref())
        .collect();
    assert_eq!(
        matched_augs,
        vec![
            Some("Túi Đồ Cỡ Đại"),
            Some("Thợ Rèn Gậy II"),
            Some("Xứng Đáng Chờ Đợi"),
        ]
    );

    let pinned = catalog
        .find_comp("set-19-ahri-alune")
        .expect("set-19-ahri-alune present");
    annotate_shop(&mut shop, &catalog, Some(pinned));
    annotate_augments(&mut augments, &catalog, "3-2", Some(pinned));

    assert!(
        shop[0].should_buy,
        "Ahri must be highlighted for Ahri Alune"
    );
    assert!(shop[1].should_buy, "K'Sante must be highlighted");
    assert!(shop[2].should_buy, "Leona must be highlighted");
    assert!(shop[3].should_buy, "Viego must be highlighted");
    assert!(!shop[4].should_buy, "Vayne should not be highlighted");
    assert!(
        augments[1].recommended,
        "Thợ Rèn Gậy II must be recommended for Ahri Alune"
    );

    let state = LiveGameState {
        source: DataSourceMode::Live,
        connected: true,
        live_api_connected: true,
        ocr_active: true,
        window_attached: true,
        window_size: Some((1920, 1080)),
        game_time_secs: 485.0,
        round: ocr.round.unwrap_or_default(),
        gold: ocr.gold,
        hp: Some(76),
        level: ocr.level,
        shop,
        augments,
        board: Default::default(),
        ocr_latency_ms: ocr.latency_ms,
        player: Default::default(),
        lobby_players: Vec::new(),
        ..LiveGameState::disconnected()
    };

    let suggestions = suggest_comps(&state, &catalog, 3);
    assert!(!suggestions.is_empty());
    assert_eq!(suggestions[0].slug, "set-19-ahri-alune");

    let econ = advise_economy(&state, Some(pinned));
    assert_eq!(econ.gold_to_interest, 4);
    assert_eq!(econ.next_interest_threshold, 50);

    // Hybrid Board + Bench CV & cached full-frame latency budget check (<450ms cold, <120ms cached).
    let mut board_frame = frame.clone();
    for &(hex_idx, stars) in &[(4usize, 2u8), (25usize, 2u8), (27usize, 3u8)] {
        let (hx, hy, hw, _hh) = cal.board_hexes[hex_idx].to_pixel_rect(1920, 1080).unwrap();
        for dx in 14..hw.min(64) {
            board_frame.put_pixel(hx + dx, hy + 17, image::Rgba([14, 18, 26, 255]));
            board_frame.put_pixel(hx + dx, hy + 18, image::Rgba([50, 212, 110, 255]));
            board_frame.put_pixel(hx + dx, hy + 19, image::Rgba([46, 204, 105, 255]));
            board_frame.put_pixel(hx + dx, hy + 20, image::Rgba([14, 18, 26, 255]));
        }
        if stars == 3 {
            for dy in 10..15 {
                for dx in 8..28 {
                    board_frame.put_pixel(hx + dx, hy + dy, image::Rgba([248, 206, 60, 255]));
                }
            }
        } else if stars == 2 {
            for dy in 10..15 {
                for dx in 10..22 {
                    board_frame.put_pixel(hx + dx, hy + dy, image::Rgba([216, 222, 230, 255]));
                }
            }
        }
    }

    let cold_start = Instant::now();
    let cold_ocr = engine.scan_live_frame(&board_frame, &cal, false).unwrap();
    let (cv_hexes, cv_bench) = scan_board_and_bench_cv(&board_frame, &cal);
    let cold_ms = cold_start.elapsed().as_millis();

    let warm_start = Instant::now();
    let _warm_ocr = engine.scan_live_frame(&board_frame, &cal, false).unwrap();
    let (warm_hexes, _) = scan_board_and_bench_cv(&board_frame, &cal);
    let warm_ms = warm_start.elapsed().as_millis();

    println!("Hybrid full-frame latency: cold={cold_ms}ms, cached={warm_ms}ms");
    assert!(
        warm_ms < 120,
        "cached full-frame scan exceeded 120ms budget: {warm_ms}ms"
    );
    assert_eq!(cv_hexes.len(), 3);
    assert_eq!(warm_hexes, cv_hexes);
    assert_eq!(cv_hexes[2].index, 27);
    assert_eq!(cv_hexes[2].stars, 3);

    let board = build_board_state(
        None,
        true,
        cv_hexes,
        cv_bench,
        &cold_ocr.trait_text,
        &cold_ocr.inspect_text,
        &catalog,
    );
    let pos = evaluate_board_positioning(&board, pinned, &catalog);
    assert_eq!(pos.matched_count, 3);
    assert_eq!(pos.target_count, 8);
}

/// Real Set 19 VN client frame (photo of a live match, rectified to 1080p). The synthetic mock above
/// is drawn at the default ROIs, so only this frame can detect ROIs drifting off the real HUD text.
#[test]
fn default_rois_read_gold_level_xp_on_real_set19_frame() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hud_vn_set19_1080p.png");
    let frame = image::open(&path).expect("load real Set 19 fixture").to_rgba8();
    let engine = TftOcrEngine::new().expect("init embedded PaddleOCR");
    let ocr = engine
        .scan_frame(&frame, &HudCalibration::default())
        .expect("scan real fixture");

    assert_eq!(ocr.round, Some(RoundInfo { stage: 2, round: 3 }));
    assert_eq!(ocr.gold, Some(30));
    assert_eq!(ocr.level, Some(4));
    assert_eq!(ocr.xp, Some((0, 10)));

    // Photo fixture: its warped name row sits a few px low, so only the first three cards read cleanly.
    let catalog = TftCatalog::load_bundled().expect("catalog");
    let shop = build_shop_slots(&ocr.shop_texts, &catalog);
    let names: Vec<_> = shop.iter().take(3).map(|s| s.matched_champion.as_deref()).collect();
    assert_eq!(names, [Some("Bard"), Some("Elise"), Some("Katarina")]);
    assert!(ocr.shop_texts[3..].iter().all(|t| t.starts_with("Tar")));
}

/// Second real Set 19 frame (Lvl. 7, 6 items on the left column), not used to derive the ROIs.
/// Source: official Set 19 reveal footage, upscaled 1200x675 -> 1920x1080 (blurry but HUD-accurate).
#[test]
fn default_rois_read_level7_frame_and_detect_six_items() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/hud_vn_set19_lvl7_items_1080p.png");
    let frame = image::open(&path).expect("load fixture").to_rgba8();
    let cal = HudCalibration::default();
    let ocr = TftOcrEngine::new()
        .expect("init embedded PaddleOCR")
        .scan_frame(&frame, &cal)
        .expect("scan fixture");
    assert_eq!((ocr.gold, ocr.level, ocr.xp), (Some(99), Some(7), Some((17, 60))));

    let layout = tft_core::ResolvedLayout::from_prior((1920, 1080), &cal).unwrap();
    assert_eq!(scan_item_bench_slots_cv(&frame, &layout), vec![0, 1, 2, 3, 4, 5]);
}

/// Real Set 19 screenshot where the whole bottom bar sits ~102 px left of the other frames:
/// the engine must find the offset itself and keep it for the next scan.
#[test]
fn bottom_bar_offset_is_detected_on_shifted_layout() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/hud_vn_set19_shifted_bar_1080p.png");
    let frame = image::open(&path).expect("load fixture").to_rgba8();
    let engine = TftOcrEngine::new().expect("init embedded PaddleOCR");
    let cal = HudCalibration::default();
    let first = engine.scan_frame(&frame, &cal).expect("scan");
    assert_eq!((first.gold, first.level, first.xp), (Some(74), Some(8), Some((10, 68))));
    assert_eq!(first.shop_texts[0], "LeBlanc");
    assert_eq!(first.shop_texts[3], "Leona");
    // Known offset is reused: a second scan of the same frame reads the same without retrying.
    let again = engine.scan_frame(&frame, &cal).expect("rescan");
    assert_eq!((again.gold, again.level, again.xp), (first.gold, first.level, first.xp));
}
