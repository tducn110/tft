use super::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrDiagnostic {
    pub window_found: bool,
    pub window_size: Option<(u32, u32)>,
    pub engine_ready: bool,
    pub latency_ms: u64,
    pub stage_text: String,
    pub gold_text: String,
    pub level_text: String,
    pub trait_text: String,
    pub inspect_text: String,
    pub board_hex_count: usize,
    pub bench_count: usize,
    pub shop_texts: Vec<String>,
    pub augment_texts: Vec<String>,
    pub message: String,
}

#[tauri::command]
pub(crate) async fn save_diagnostic_capture(app: AppHandle) -> Result<String, String> {
    let capture_excluded = app
        .state::<AppState>()
        .capture_excluded
        .load(Ordering::Relaxed);
    tokio::task::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let rect = win_overlay::find_tft_client_rect().ok_or_else(|| {
            "Chưa thấy cửa sổ TFT ở chế độ Fullscreen/Borderless để chụp mẫu".to_string()
        })?;
        let frame = {
            let mut buf = state
                .capture_buffer
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            win_overlay::capture_client_rect_reused(&mut buf, rect, capture_excluded)
                .map_err(|e| e.to_string())?
        };
        let layout = state
            .calibrator
            .resolve(Some(&frame), (rect.width, rect.height), &state.calibration)
            .ok_or_else(|| "Không thể giải quyết bố cục tọa độ cho khung hình".to_string())?;
        let ocr = match state.ocr_engine.get() {
            Some(Ok(engine)) => engine
                .scan_frame_resolved(&frame, &layout, true)
                .unwrap_or_default(),
            _ => Default::default(),
        };
        let snap = state.build_snapshot();
        let dir = data_dir().join("diagnostics");
        let bundle_dir =
            write_diagnostic_bundle(&dir, &frame, &state.calibration, &layout, &ocr, &snap.state)
                .map_err(|e| e.to_string())?;
        Ok(bundle_dir.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn diagnose_ocr(app: AppHandle) -> Result<OcrDiagnostic, String> {
    tokio::task::spawn_blocking(move || diagnose_ocr_state(&app.state::<AppState>()))
        .await
        .map_err(|e| e.to_string())
}

pub(crate) fn empty_ocr_diagnostic(
    window_found: bool,
    window_size: Option<(u32, u32)>,
    engine_ready: bool,
    message: String,
) -> OcrDiagnostic {
    OcrDiagnostic {
        window_found,
        window_size,
        engine_ready,
        latency_ms: 0,
        stage_text: String::new(),
        gold_text: String::new(),
        level_text: String::new(),
        trait_text: String::new(),
        inspect_text: String::new(),
        board_hex_count: 0,
        bench_count: 0,
        shop_texts: vec![],
        augment_texts: vec![],
        message,
    }
}

pub(crate) fn diagnose_ocr_state(state: &AppState) -> OcrDiagnostic {
    let engine_ready = matches!(state.ocr_engine.get(), Some(Ok(_)));
    let Some(rect) = win_overlay::find_tft_client_rect() else {
        return empty_ocr_diagnostic(
            false,
            None,
            engine_ready,
            "Chưa thấy cửa sổ trận TFT. Hãy mở trận TFT ở chế độ Borderless hoặc Windowed."
                .to_string(),
        );
    };

    let cal = &state.calibration;
    let capture_excluded = state.capture_excluded.load(Ordering::Relaxed);
    let frame = match win_overlay::capture_client_rect(rect, capture_excluded) {
        Ok(f) => f,
        Err(e) => {
            return empty_ocr_diagnostic(
                true,
                Some((rect.width, rect.height)),
                engine_ready,
                format!("Lỗi BitBlt capture: {e}"),
            );
        }
    };
    let (cv_hexes, cv_bench) = scan_board_and_bench_cv(&frame, cal);

    match state.ocr_engine.get() {
        Some(Ok(engine)) => match engine.scan_frame(&frame, cal) {
            Ok(res) => OcrDiagnostic {
                window_found: true,
                window_size: Some((rect.width, rect.height)),
                engine_ready: true,
                latency_ms: res.latency_ms,
                stage_text: res.stage_text,
                gold_text: res.gold_text,
                level_text: res.level_text,
                trait_text: res.trait_text,
                inspect_text: res.inspect_text,
                board_hex_count: cv_hexes.len(),
                bench_count: cv_bench.len(),
                shop_texts: res.shop_texts.to_vec(),
                augment_texts: res.augment_texts.to_vec(),
                message: "Chụp & chạy PaddleOCR + quét Bàn cờ thành công".to_string(),
            },
            Err(e) => empty_ocr_diagnostic(
                true,
                Some((rect.width, rect.height)),
                true,
                format!("Lỗi chạy OCR: {e}"),
            ),
        },
        Some(Err(err)) => empty_ocr_diagnostic(
            true,
            Some((rect.width, rect.height)),
            false,
            format!("Lỗi khởi tạo PaddleOCR: {err}"),
        ),
        None => empty_ocr_diagnostic(
            true,
            Some((rect.width, rect.height)),
            false,
            "PaddleOCR đang nạp model ONNX...".to_string(),
        ),
    }
}
