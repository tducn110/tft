#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--self-test") {
        let result = tft_core::TftCatalog::load_bundled().and_then(|_| {
            let engine = tft_core::TftOcrEngine::new()?;
            let frame = image::load_from_memory(include_bytes!(
                "../../crates/tft-core/tests/fixtures/hud_mock_1080p.png"
            ))?
            .to_rgba8();
            let hud = engine.scan_frame(&frame, &tft_core::HudCalibration::default())?;
            anyhow::ensure!(
                hud.round == Some(tft_core::RoundInfo { stage: 3, round: 2 })
                    && hud.gold == Some(46)
                    && hud.level == Some(6),
                "Embedded HUD fixture was not recognized correctly"
            );
            Ok(())
        });
        if let Err(err) = result {
            eprintln!("OCR self-test failed: {err:#}");
            std::process::exit(1);
        }
        return;
    }
    tft_overlay_lib::run()
}
