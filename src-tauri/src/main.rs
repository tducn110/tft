#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--self-test") {
        let result = tft_core::TftCatalog::load_bundled().and_then(|catalog| {
            let engine = tft_core::TftOcrEngine::new()?;
            eprintln!("Self-test OCR backend: {}", engine.backend_label());
            let mut frame = image::load_from_memory(include_bytes!(
                "../../crates/tft-core/tests/fixtures/hud_mock_1080p.png"
            ))?
            .to_rgba8();
            let cal = tft_core::HudCalibration::default();
            let hud = engine.scan_frame(&frame, &cal)?;
            anyhow::ensure!(
                hud.round == Some(tft_core::RoundInfo { stage: 3, round: 2 })
                    && hud.gold == Some(46)
                    && hud.level == Some(6),
                "Embedded HUD fixture was not recognized correctly"
            );

            // Smoke-test Hybrid Board CV + positioning advisor on embedded 1080p frame.
            let (hx, hy, hw, _) = cal.board_hexes[27]
                .to_pixel_rect(frame.width(), frame.height())
                .ok_or_else(|| anyhow::anyhow!("Invalid default board hex geometry"))?;
            for dx in 14..hw.min(64) {
                frame.put_pixel(hx + dx, hy + 17, image::Rgba([14, 18, 26, 255]));
                frame.put_pixel(hx + dx, hy + 18, image::Rgba([50, 212, 110, 255]));
                frame.put_pixel(hx + dx, hy + 19, image::Rgba([46, 204, 105, 255]));
                frame.put_pixel(hx + dx, hy + 20, image::Rgba([14, 18, 26, 255]));
            }
            let (hexes, _) = tft_core::scan_board_and_bench_cv(&frame, &cal);
            anyhow::ensure!(
                hexes.iter().any(|h| h.index == 27 && h.stars == 1),
                "Hybrid Board CV self-test failed to detect synthetic allied unit"
            );
            let board = tft_core::build_board_state(None, false, hexes, vec![], "", "", &catalog);
            if let Some(comp) = catalog.find_comp("set-19-ahri-alune") {
                let pos = tft_core::evaluate_board_positioning(&board, comp, &catalog);
                anyhow::ensure!(pos.matched_count == 1, "Board positioning self-test mismatch");
            }
            Ok(())
        });
        if let Err(err) = result {
            eprintln!("OCR & Board self-test failed: {err:#}");
            std::process::exit(1);
        }
        return;
    }
    tft_overlay_lib::run()
}
