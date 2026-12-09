use crate::coords::crop_region;
use crate::data::{TftCatalog, normalize_vi_text};
use crate::types::{AugmentChoiceState, HudCalibration, RoundInfo, ShopSlotState, MAX_LEVEL};
use image::{DynamicImage, Rgb, RgbImage, RgbaImage, imageops};
use oar_ocr::oarocr::{OAROCR, OAROCRBuilder};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

static DET_MODEL: &[u8] = include_bytes!("../models/pp-ocrv5_mobile_det.onnx");
static REC_MODEL: &[u8] = include_bytes!("../models/latin_pp-ocrv5_mobile_rec.onnx");
static LATIN_DICT: &str = include_str!("../models/ppocrv5_latin_dict.txt");

#[derive(Debug, Clone, Default)]
pub struct HudOcrResult {
    pub stage_text: String,
    pub gold_text: String,
    pub level_text: String,
    pub trait_text: String,
    pub inspect_text: String,
    pub round: Option<RoundInfo>,
    pub gold: Option<u8>,
    pub level: Option<u8>,
    pub shop_texts: [String; 5],
    pub augment_texts: [String; 3],
    pub latency_ms: u64,
    pub inferred_regions: usize,
}

/// Embedded PaddleOCR engine (`PP-OCRv5_mobile_det` + `latin_pp-ocrv5_mobile_rec`)
/// with region pixel-hash caching so unchanged HUD crops skip ONNX inference.
pub struct TftOcrEngine {
    pipeline: OAROCR,
    cache: Mutex<HashMap<&'static str, (u64, String)>>,
}

impl TftOcrEngine {
    pub fn new() -> anyhow::Result<Self> {
        let pipeline = OAROCRBuilder::new(DET_MODEL.to_vec(), REC_MODEL.to_vec(), "")
            .character_dict_content(LATIN_DICT)
            .build()?;
        Ok(Self {
            pipeline,
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// Recognize a single RGBA image crop (upscaled & padded for small HUD text).
    pub fn recognize_crop_text(&self, crop: &RgbaImage) -> anyhow::Result<String> {
        let prepared = prepare_hud_crop(crop)?;
        let preds = self.pipeline.predict(vec![prepared])?;
        let text = preds
            .first()
            .map(|r| r.all_text().join(" ").trim().to_string())
            .unwrap_or_default();
        Ok(text)
    }

    /// Read Stage, Gold, Level, 5 Shop cards, and 3 Augment titles from a captured TFT window frame.
    pub fn scan_frame(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
    ) -> anyhow::Result<HudOcrResult> {
        self.scan_frame_opts(frame, cal, true)
    }

    pub fn scan_live_frame(&self, frame: &RgbaImage, cal: &HudCalibration, force_augments: bool) -> anyhow::Result<HudOcrResult> {
        let started = Instant::now();
        let mut result = self.scan_frame_opts(frame, cal, false)?;
        if force_augments || result.round.is_some_and(|r| matches!((r.stage, r.round), (2, 1) | (3, 2) | (4, 2))) {
            let augments = self.scan_selected_regions(frame, cal, false, true)?;
            result.augment_texts = augments.augment_texts;
            result.inferred_regions += augments.inferred_regions;
        }
        result.latency_ms = started.elapsed().as_millis() as u64;
        Ok(result)
    }

    /// Read HUD regions with optional 3-card Augment scanning (skipping center-screen
    /// augment crops during regular combat rounds saves unnecessary ONNX work).
    pub fn scan_frame_opts(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
        include_augments: bool,
    ) -> anyhow::Result<HudOcrResult> {
        self.scan_selected_regions(frame, cal, true, include_augments)
    }

    fn scan_selected_regions(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
        include_base: bool,
        include_augments: bool,
    ) -> anyhow::Result<HudOcrResult> {
        let started = Instant::now();
        cal.validate()?;
        anyhow::ensure!(frame.width() >= 16 && frame.height() >= 16, "Captured frame is too small");
        let mut keys = if include_base { vec![
            ("stage", cal.stage),
            ("gold", cal.gold),
            ("level", cal.level),
            ("traits", cal.trait_panel),
            ("inspect", cal.inspect_panel),
            ("shop_0", cal.shop_slots[0]),
            ("shop_1", cal.shop_slots[1]),
            ("shop_2", cal.shop_slots[2]),
            ("shop_3", cal.shop_slots[3]),
            ("shop_4", cal.shop_slots[4]),
        ] } else { Vec::new() };
        if include_augments {
            keys.push(("aug_0", cal.augment_slots[0]));
            keys.push(("aug_1", cal.augment_slots[1]));
            keys.push(("aug_2", cal.augment_slots[2]));
        }

        let mut resolved: HashMap<&'static str, String> = HashMap::with_capacity(keys.len());
        let mut pending_keys = Vec::new();
        let mut pending_imgs = Vec::new();
        let mut pending_hashes = Vec::new();

        {
            let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            for (key, rect) in keys {
                let Some(crop) = crop_region(frame, rect, cal) else {
                    continue;
                };
                let hash = fnv1a_64(&crop);
                if let Some((prev_hash, prev_text)) = cache.get(key) {
                    if *prev_hash == hash {
                        resolved.insert(key, prev_text.clone());
                        continue;
                    }
                }
                pending_keys.push(key);
                pending_hashes.push(hash);
                pending_imgs.push(prepare_hud_crop(&crop)?);
            }
        }

        let inferred_regions = pending_keys.len();
        if !pending_imgs.is_empty() {
            let preds = self.pipeline.predict(pending_imgs)?;
            anyhow::ensure!(preds.len() == pending_keys.len(), "OCR returned an incomplete batch");
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            for ((key, hash), pred) in pending_keys
                .into_iter()
                .zip(pending_hashes)
                .zip(preds.into_iter())
            {
                let text = if key == "traits" {
                    pred.all_text().join("\n").trim().to_string()
                } else {
                    pred.all_text().join(" ").trim().to_string()
                };
                cache.insert(key, (hash, text.clone()));
                resolved.insert(key, text);
            }
        }

        let round = resolved.get("stage").and_then(|s| parse_stage_text(s));
        let gold = resolved.get("gold").and_then(|s| parse_uint_text(s, 0, 255));
        let level = resolved.get("level").and_then(|s| parse_uint_text(s, 1, MAX_LEVEL));
        let shop_texts = [
            resolved.remove("shop_0").unwrap_or_default(),
            resolved.remove("shop_1").unwrap_or_default(),
            resolved.remove("shop_2").unwrap_or_default(),
            resolved.remove("shop_3").unwrap_or_default(),
            resolved.remove("shop_4").unwrap_or_default(),
        ];
        let augment_texts = [
            resolved.remove("aug_0").unwrap_or_default(),
            resolved.remove("aug_1").unwrap_or_default(),
            resolved.remove("aug_2").unwrap_or_default(),
        ];

        Ok(HudOcrResult {
            stage_text: resolved.remove("stage").unwrap_or_default(),
            gold_text: resolved.remove("gold").unwrap_or_default(),
            level_text: resolved.remove("level").unwrap_or_default(),
            trait_text: resolved.remove("traits").unwrap_or_default(),
            inspect_text: resolved.remove("inspect").unwrap_or_default(),
            round,
            gold,
            level,
            shop_texts,
            augment_texts,
            latency_ms: started.elapsed().as_millis() as u64,
            inferred_regions,
        })
    }
}

pub fn build_shop_slots(texts: &[String; 5], catalog: &TftCatalog) -> Vec<ShopSlotState> {
    texts
        .iter()
        .enumerate()
        .map(|(slot, raw)| {
            let matched = catalog.match_champion(raw);
            ShopSlotState {
                slot,
                raw_text: raw.clone(),
                matched_champion: matched.as_ref().map(|m| m.champion.name.clone()),
                matched_api_name: matched.as_ref().map(|m| m.champion.id.clone()),
                icon_url: matched.as_ref().map(|m| m.champion.icon_url.clone()).unwrap_or_default(),
                cost: matched.as_ref().map(|m| m.champion.cost),
                should_buy: false,
                highlight_reason: None,
            }
        })
        .collect()
}

/// Only emit augment choice state when at least one card matches a known TFT augment,
/// avoiding noisy center-screen arena text during combat rounds.
pub fn build_augment_slots(texts: &[String; 3], catalog: &TftCatalog) -> Vec<AugmentChoiceState> {
    let matches: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(slot, raw)| (slot, raw.clone(), catalog.match_augment(raw)))
        .collect();

    if !matches.iter().any(|(_, raw, m)| m.is_some() || {
        let name = normalize_vi_text(raw);
        !name.is_empty() && catalog.dataset.augments.iter().any(|a| normalize_vi_text(&a.name) == name)
    }) {
        return Vec::new();
    }

    matches
        .into_iter()
        .map(|(slot, raw_text, matched)| AugmentChoiceState {
            slot,
            raw_text,
            matched_augment: matched.as_ref().map(|m| m.augment.name.clone()),
            icon_url: matched.as_ref().map(|m| m.augment.icon_url.clone()).unwrap_or_default(),
            tier: matched.as_ref().and_then(|m| m.augment.tier.clone()),
            rarity: matched
                .as_ref()
                .map(|m| m.augment.rarity.clone())
                .unwrap_or_default(),
            description: matched
                .as_ref()
                .map(|m| m.augment.description.clone())
                .unwrap_or_default(),
            recommended: false,
            reason: None,
        })
        .collect()
}

/// Upscale small HUD crops 3x and add a dark padding border so PP-OCRv5 DBNet
/// reliably detects tight single-line labels (adapted from `TFT-OCR-BOT/ocr.py`).
pub fn prepare_hud_crop(crop: &RgbaImage) -> anyhow::Result<RgbImage> {
    anyhow::ensure!(crop.width() > 0 && crop.height() > 0, "OCR crop is empty");
    // Tall multi-line panels (e.g. left Trait Tracker) need only 1.6x upscale,
    // while tight single-line labels use 3.0x upscale for crisp DBNet detection.
    let target_scale: f64 = if crop.height() > 120 { 1.6 } else { 3.0 };
    let scale = target_scale.min(2048.0 / crop.width().max(crop.height()) as f64);
    let w = (crop.width() as f64 * scale).round().max(96.0) as u32;
    let h = (crop.height() as f64 * scale).round().max(48.0) as u32;
    let resized = DynamicImage::ImageRgba8(crop.clone())
        .resize_exact(w, h, imageops::FilterType::CatmullRom)
        .to_rgb8();

    let pad = 16u32;
    let mut canvas = RgbImage::from_pixel(w + pad * 2, h + pad * 2, Rgb([12, 16, 24]));
    imageops::overlay(&mut canvas, &resized, pad as i64, pad as i64);
    Ok(canvas)
}

fn fnv1a_64(crop: &RgbaImage) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in crop.width().to_le_bytes().into_iter()
        .chain(crop.height().to_le_bytes()).chain(crop.as_raw().iter().copied()) {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Parse `"Vòng 3-2"`, `"3-2"`, `"3:2"`, `"Stage 4-1"` into `RoundInfo`.
pub fn parse_stage_text(raw: &str) -> Option<RoundInfo> {
    let normalized: String = raw
        .chars()
        .map(|c| match c {
            'l' | 'I' | '|' => '1',
            'O' | 'o' => '0',
            ':' | '.' | '—' | '–' => '-',
            other => other,
        })
        .collect();

    let bytes = normalized.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i].is_ascii_digit() {
            if i > 0 && (bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'-') { continue; }
            let stage = bytes[i] - b'0';
            if !(1..=9).contains(&stage) {
                continue;
            }
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'-' {
                j += 1;
                while j < bytes.len() && bytes[j] == b' ' {
                    j += 1;
                }
                if j < bytes.len() && bytes[j].is_ascii_digit() {
                    let round = bytes[j] - b'0';
                    if (1..=8).contains(&round) && !bytes.get(j + 1).is_some_and(u8::is_ascii_digit) {
                        return Some(RoundInfo { stage, round });
                    }
                }
            }
        }
    }
    None
}

/// Parse integers from noisy VN HUD labels such as `"Cấp 6"`, `"Vàng 48"`, `"52"`.
pub fn parse_uint_text(raw: &str, min: u8, max: u8) -> Option<u8> {
    let lower = raw.trim().to_lowercase();
    let numeric = ["cấp", "cap", "vàng", "vang", "level", "gold"].iter()
        .find_map(|label| lower.strip_prefix(label)).unwrap_or(&lower);
    let token = numeric.split(|c: char| !c.is_alphanumeric() && !matches!(c, '|' | '-' | '+'))
        .find(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || matches!(c, 'o' | 'l' | 'i' | '|')))?;
    let digits: String = token.chars().map(|c| match c {
        'o' => '0', 'l' | 'i' | '|' => '1', other => other,
    }).collect();
    let val: u16 = digits.parse().ok()?;
    if val >= min as u16 && val <= max as u16 {
        Some(val as u8)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_cache_includes_dimensions_and_preparation_is_bounded() {
        let wide = RgbaImage::new(32, 1);
        let tall = RgbaImage::new(1, 32);
        assert_eq!(wide.as_raw(), tall.as_raw());
        assert_ne!(fnv1a_64(&wide), fnv1a_64(&tall));
        assert!(prepare_hud_crop(&RgbaImage::new(0, 0)).is_err());
        let crop = prepare_hud_crop(&RgbaImage::new(4096, 1)).unwrap();
        assert!(crop.width() <= 2080 && crop.height() <= 2080);
    }

    #[test]
    fn parses_vietnamese_stage_gold_level() {
        assert_eq!(parse_stage_text("Vòng 3-2"), Some(RoundInfo { stage: 3, round: 2 }));
        assert_eq!(parse_stage_text("Vong 4:5"), Some(RoundInfo { stage: 4, round: 5 }));
        assert_eq!(parse_stage_text("l-4"), Some(RoundInfo { stage: 1, round: 4 }));
        assert_eq!(parse_uint_text("Cấp 8", 1, 10), Some(8));
        assert_eq!(parse_uint_text("Vàng 52", 0, 255), Some(52));
        assert_eq!(parse_uint_text("4O", 0, 255), Some(40));
    }

    #[test]
    fn embedded_paddle_ocr_engine_initializes_and_reads_synthetic_crop() {
        let engine = TftOcrEngine::new().expect("embedded PP-OCRv5 engine init");
        let img = RgbaImage::from_pixel(140, 32, image::Rgba([16, 22, 32, 255]));
        let text = engine.recognize_crop_text(&img).expect("inference runs without error");
        assert!(text.is_empty());
    }
}
