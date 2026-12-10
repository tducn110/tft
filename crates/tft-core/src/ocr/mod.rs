use crate::calibration::ResolvedLayout;
use crate::data::{TftCatalog, normalize_vi_text};
use crate::tuning::Tuning;
use crate::types::{AugmentChoiceState, HudCalibration, MAX_LEVEL, RoundInfo, ShopSlotState};
use image::{GenericImageView, Rgb, RgbImage, Rgba, RgbaImage, imageops};
use oar_ocr::core::config::{OrtExecutionProvider, OrtGraphOptimizationLevel, OrtSessionConfig};
use oar_ocr::core::traits::{OrtConfigurable, adapter::AdapterBuilder};
use oar_ocr::domain::adapters::{TextRecognitionAdapter, TextRecognitionAdapterBuilder};
use oar_ocr::domain::tasks::{TextDetectionConfig, TextRecognitionConfig};
use oar_ocr::models::recognition::crnn::{CtcDecoding, RecognitionPreprocessing};
use oar_ocr::oarocr::{OAROCR, OAROCRBuilder};
use oar_ocr::processors::LimitType;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicI32;
use std::time::Instant;

mod cache;
mod catalog;
mod crop;
mod hardware;
mod parse;
mod routing;
mod scan;

pub use catalog::{build_augment_slots, build_shop_slots};
pub use crop::{prepare_hud_crop, prepare_hud_crop_view};
pub use hardware::{GpuAdapterInfo, OcrAccelerator, OcrVramProfile, plan_vram_profile};
pub use parse::{parse_stage_text, parse_timer_text, parse_uint_text, parse_xp_text};

use cache::{
    CropFingerprint, can_promote_to_cross_cache, compute_crop_fingerprint, cross_cache_group,
    fingerprint_matches, fingerprint_matches_strict,
};
use crop::extract_single_line_rgb;
use hardware::{build_line_recognizer, build_ocr_pipeline, detect_hardware_gpu};
use routing::{is_single_line_key, single_line_needs_dbnet_fallback};
#[derive(Debug, Clone, Default)]
pub struct HudOcrResult {
    pub stage_text: String,
    pub gold_text: String,
    pub level_text: String,
    pub xp_text: String,
    pub round_timer_text: String,
    pub trait_text: String,
    pub inspect_text: String,
    pub unit_inspect_text: String,
    pub round: Option<RoundInfo>,
    pub gold: Option<u8>,
    pub level: Option<u8>,
    pub xp: Option<(u8, u8)>,
    pub round_timer_secs: Option<u8>,
    pub shop_texts: [String; 5],
    pub augment_texts: [String; 3],
    pub latency_ms: u64,
    pub inferred_regions: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
}

/// Adaptive OCR routing mask so callers skip unneeded ROIs (e.g. skip gold/level when Live API
/// is active, skip `unit_inspect` when cursor isn't hovering a slot, or run augment-only fast path).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OcrScanRequest {
    pub include_base: bool,
    pub include_gold: bool,
    pub include_level: bool,
    pub include_xp: bool,
    pub include_round_timer: bool,
    pub include_traits: bool,
    pub include_inspect: bool,
    pub include_shop: bool,
    pub include_unit_inspect: bool,
    pub include_augments: bool,
}

impl Default for OcrScanRequest {
    fn default() -> Self {
        Self {
            include_base: true,
            include_gold: true,
            include_level: true,
            include_xp: true,
            include_round_timer: true,
            include_traits: true,
            include_inspect: true,
            include_shop: true,
            include_unit_inspect: true,
            include_augments: false,
        }
    }
}

/// Embedded PaddleOCR engine (`PP-OCRv5_mobile_det` + `latin_pp-ocrv5_mobile_rec`)
/// with DirectML/CUDA VRAM partitioning, safe CPU fallback, direct CRNN fast path, and region pixel-hash caching.
pub struct TftOcrEngine {
    pipeline: OAROCR,
    recognizer: TextRecognitionAdapter,
    tuning: Tuning,
    vram_profile: OcrVramProfile,
    cache: Mutex<HashMap<&'static str, (CropFingerprint, String)>>,
    cross_cache: Mutex<HashMap<&'static str, Vec<(CropFingerprint, String)>>>,
    /// Last horizontal offset (px at 1080p) of the bottom HUD bar that produced a readable level/xp.
    bottom_dx_px: AtomicI32,
}

impl TftOcrEngine {
    pub fn new() -> anyhow::Result<Self> {
        Self::new_with_tuning(Tuning::default())
    }

    pub fn new_with_tuning(tuning: Tuning) -> anyhow::Result<Self> {
        let adapter = detect_hardware_gpu();
        let env_device = std::env::var("TFT_OCR_DEVICE").ok();
        let env_vram_mb = std::env::var("TFT_OCR_VRAM_MB")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        let profile = plan_vram_profile(
            adapter.as_ref(),
            env_device.as_deref(),
            env_vram_mb,
            cfg!(target_os = "windows"),
            cfg!(feature = "cuda"),
        );

        let (pipeline, recognizer, vram_profile) = match (
            build_ocr_pipeline(&profile),
            build_line_recognizer(&profile),
        ) {
            (Ok(pipeline), Ok(recognizer)) => (pipeline, recognizer, profile),
            (Err(err), _) | (_, Err(err)) if profile.accelerator != OcrAccelerator::Cpu => {
                eprintln!(
                    "GPU OCR init failed ({}); falling back to CPU: {err:#}",
                    profile.label()
                );
                let cpu_profile = OcrVramProfile::cpu();
                (
                    build_ocr_pipeline(&cpu_profile)?,
                    build_line_recognizer(&cpu_profile)?,
                    cpu_profile,
                )
            }
            (Err(err), _) | (_, Err(err)) => return Err(err),
        };

        Ok(Self {
            pipeline,
            recognizer,
            tuning,
            vram_profile,
            cache: Mutex::new(HashMap::new()),
            cross_cache: Mutex::new(HashMap::new()),
            bottom_dx_px: AtomicI32::new(0),
        })
    }

    pub fn vram_profile(&self) -> &OcrVramProfile {
        &self.vram_profile
    }

    pub fn backend_label(&self) -> String {
        self.vram_profile.label()
    }

    /// Clear both per-slot cache and cross-slot persistent cache (used in cold benchmarks/tests).
    pub fn clear_cache(&self) {
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.cross_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Clear per-match/per-slot cache while retaining validated cross-slot templates
    /// (Shop champions, Augment titles, HUD digits) across matches at the same resolution.
    pub fn clear_session_cache(&self) {
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Recognize a single RGBA image crop (blank pre-filter + CRNN fast path with DBNet fallback).
    pub fn recognize_crop_text(&self, crop: &RgbaImage) -> anyhow::Result<String> {
        if !compute_crop_fingerprint(crop).has_text_signal(&self.tuning) {
            return Ok(String::new());
        }
        if crop.height() <= 96 {
            let line_img = extract_single_line_rgb(crop);
            if let Ok(readings) = self.recognizer.read_lines(
                &[line_img],
                RecognitionPreprocessing::Standard,
                CtcDecoding::Standard,
                1,
            ) {
                if let Some(reading) = readings.first() {
                    let trimmed = reading.text.trim();
                    if !trimmed.is_empty() && reading.confidence >= 0.75 {
                        return Ok(trimmed.to_string());
                    }
                }
            }
        }
        let prepared = prepare_hud_crop_view(crop)?;
        let preds = self.pipeline.predict(vec![prepared])?;
        let text = preds
            .first()
            .map(|r| r.all_text().join(" ").trim().to_string())
            .unwrap_or_default();
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_cache_includes_dimensions_and_preparation_is_bounded() {
        let wide = RgbaImage::new(32, 1);
        let tall = RgbaImage::new(1, 32);
        assert!(!fingerprint_matches(
            &compute_crop_fingerprint(&wide),
            &compute_crop_fingerprint(&tall),
            &Tuning::default(),
        ));
        // Minor +/-3 background luminance jitter stays in the tolerant threshold, while glyph changes miss.
        let base = RgbaImage::from_pixel(40, 20, image::Rgba([20, 22, 24, 255]));
        let jittered = RgbaImage::from_pixel(40, 20, image::Rgba([23, 25, 27, 255]));
        assert!(fingerprint_matches(
            &compute_crop_fingerprint(&base),
            &compute_crop_fingerprint(&jittered),
            &Tuning::default(),
        ));
        let mut with_text = base.clone();
        with_text.put_pixel(10, 10, image::Rgba([240, 240, 240, 255]));
        assert!(!fingerprint_matches(
            &compute_crop_fingerprint(&base),
            &compute_crop_fingerprint(&with_text),
            &Tuning::default(),
        ));
        assert!(prepare_hud_crop(&RgbaImage::new(0, 0)).is_err());
        let crop = prepare_hud_crop(&RgbaImage::new(4096, 1)).unwrap();
        assert!(crop.width() <= 536 && crop.height() <= 536);
    }

    #[test]
    fn blank_crop_pre_filter_and_resolution_normalized_prepare() {
        let uniform = RgbaImage::from_pixel(160, 40, Rgba([18, 24, 34, 255]));
        assert!(!compute_crop_fingerprint(&uniform).has_text_signal(&Tuning::default()));

        let mut with_text = uniform.clone();
        for x in 30..80 {
            with_text.put_pixel(x, 20, Rgba([242, 236, 210, 255]));
        }
        assert!(compute_crop_fingerprint(&with_text).has_text_signal(&Tuning::default()));

        let large_panel = RgbaImage::from_pixel(300, 800, Rgba([18, 24, 34, 255]));
        let prepared = prepare_hud_crop(&large_panel).unwrap();
        assert!(
            prepared.width() <= 536 && prepared.height() <= 536,
            "large 1440p panels must normalize <= 512 + 24px pad, got {}x{}",
            prepared.width(),
            prepared.height()
        );
    }

    #[test]
    fn embedded_paddle_ocr_engine_initializes_and_reads_synthetic_crop() {
        let engine = TftOcrEngine::new().expect("embedded PP-OCRv5 engine init");
        let img = RgbaImage::from_pixel(140, 32, image::Rgba([16, 22, 32, 255]));
        let text = engine
            .recognize_crop_text(&img)
            .expect("inference runs without error");
        assert!(text.is_empty());
    }

    #[test]
    fn cross_slot_cache_reuses_validated_shop_template_across_slots_and_sessions() {
        let frame =
            image::load_from_memory(include_bytes!("../../tests/fixtures/hud_mock_1080p.png"))
                .unwrap()
                .to_rgba8();
        let cal = HudCalibration::default();
        let layout = ResolvedLayout::from_prior((1920, 1080), &cal).unwrap();
        let engine = TftOcrEngine::new().expect("engine init");

        let first = engine
            .scan_frame_resolved(&frame, &layout, true)
            .expect("initial scan populates cross_cache");
        assert_eq!(first.shop_texts[0], "Ahri");

        // Build a frame where slot 0 ("Ahri") moved to slot 3 (different slot, same visual crop),
        // then simulate a match boundary by calling `clear_session_cache()`.
        let mut swapped = frame.clone();
        let (s0x, s0y, s0w, s0h) = layout.pixel_rect(layout.shop_slots[0]).unwrap();
        let (s3x, s3y, s3w, s3h) = layout.pixel_rect(layout.shop_slots[3]).unwrap();
        let ahri_crop = imageops::crop_imm(&frame, s0x, s0y, s0w, s0h).to_image();
        let copy_w = s0w.min(s3w);
        let copy_h = s0h.min(s3h);
        for dy in 0..copy_h {
            for dx in 0..copy_w {
                swapped.put_pixel(s3x + dx, s3y + dy, *ahri_crop.get_pixel(dx, dy));
            }
        }

        engine.clear_session_cache();
        let second = engine
            .scan_frame_resolved(&swapped, &layout, false)
            .expect("cross_cache should hit across slots and session resets");
        assert_eq!(second.shop_texts[3], "Ahri");
        assert_eq!(
            second.inferred_regions, 0,
            "all unchanged/swapped slots must hit cross_cache without calling ONNX"
        );
        assert!(second.cache_hits >= 5);
    }
}
