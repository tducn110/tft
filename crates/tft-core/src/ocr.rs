use crate::coords::{HudAnchor, crop_region_anchored};
use crate::data::{TftCatalog, normalize_vi_text};
use crate::types::{AugmentChoiceState, HudCalibration, RoundInfo, ShopSlotState, MAX_LEVEL};
use image::{Rgb, RgbImage, RgbaImage, imageops};
use oar_ocr::core::config::{OrtExecutionProvider, OrtSessionConfig};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrAccelerator {
    Cpu,
    DirectMl,
    Cuda,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuAdapterInfo {
    pub device_id: i32,
    pub name: String,
    pub dedicated_vram_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrVramProfile {
    pub accelerator: OcrAccelerator,
    pub device_id: Option<i32>,
    pub adapter_name: Option<String>,
    pub total_vram_mb: u64,
    pub vram_budget_mb: u64,
    pub image_batch_size: usize,
    pub region_batch_size: usize,
}

impl OcrVramProfile {
    pub fn cpu() -> Self {
        Self {
            accelerator: OcrAccelerator::Cpu,
            device_id: None,
            adapter_name: None,
            total_vram_mb: 0,
            vram_budget_mb: 0,
            image_batch_size: 1,
            region_batch_size: 4,
        }
    }

    pub fn label(&self) -> String {
        match self.accelerator {
            OcrAccelerator::Cpu => format!(
                "CPU (batch {}x{})",
                self.image_batch_size, self.region_batch_size
            ),
            OcrAccelerator::DirectMl | OcrAccelerator::Cuda => {
                let kind = if self.accelerator == OcrAccelerator::Cuda {
                    "CUDA"
                } else {
                    "DirectML"
                };
                let dev = self.device_id.unwrap_or(0);
                let name = self.adapter_name.as_deref().unwrap_or("GPU");
                format!(
                    "{kind} GPU #{dev} ({name} · {} MiB, budget {} MiB, batch {}x{})",
                    self.total_vram_mb,
                    self.vram_budget_mb,
                    self.image_batch_size,
                    self.region_batch_size
                )
            }
        }
    }
}

/// Partition GPU VRAM into a safe OCR budget + batch sizes so TFT retains >=75-85% VRAM headroom.
pub fn plan_vram_profile(
    adapter: Option<&GpuAdapterInfo>,
    env_device: Option<&str>,
    env_vram_mb: Option<u64>,
    allow_directml: bool,
    allow_cuda: bool,
) -> OcrVramProfile {
    let dev_trimmed = env_device.map(str::trim).unwrap_or("");
    let dev_lower = dev_trimmed.to_ascii_lowercase();
    if dev_lower == "cpu" || (!allow_directml && !allow_cuda) {
        return OcrVramProfile::cpu();
    }

    let forced_gpu = dev_lower == "gpu" || dev_lower.starts_with("gpu:");
    let forced_id = dev_lower
        .strip_prefix("gpu:")
        .and_then(|s| s.parse::<i32>().ok())
        .filter(|&id| id >= 0);

    if !forced_gpu && adapter.is_none_or(|a| a.dedicated_vram_mb < 1536) {
        return OcrVramProfile::cpu();
    }

    let accelerator = if allow_cuda {
        OcrAccelerator::Cuda
    } else if allow_directml {
        OcrAccelerator::DirectMl
    } else {
        return OcrVramProfile::cpu();
    };

    let matched_adapter = adapter.filter(|a| forced_id.is_none_or(|id| a.device_id == id));
    let device_id = forced_id.or_else(|| matched_adapter.map(|a| a.device_id)).or(Some(0));
    let adapter_name = matched_adapter.map(|a| a.name.clone());
    let total_vram_mb = matched_adapter.map(|a| a.dedicated_vram_mb).unwrap_or(4096);

    let (mut vram_budget_mb, mut image_batch_size, mut region_batch_size) =
        if total_vram_mb >= 8192 {
            ((total_vram_mb / 4).clamp(1024, 2048), 4, 16)
        } else if total_vram_mb >= 4096 {
            ((total_vram_mb / 5).clamp(512, 1024), 2, 8)
        } else {
            (384, 1, 4)
        };

    if let Some(override_mb) = env_vram_mb.filter(|&mb| mb >= 128) {
        vram_budget_mb = override_mb.clamp(128, 4096);
        (image_batch_size, region_batch_size) = if vram_budget_mb >= 1024 {
            (4, 16)
        } else if vram_budget_mb >= 512 {
            (2, 8)
        } else {
            (1, 4)
        };
    }

    OcrVramProfile {
        accelerator,
        device_id,
        adapter_name,
        total_vram_mb,
        vram_budget_mb,
        image_batch_size,
        region_batch_size,
    }
}

#[cfg(target_os = "windows")]
fn detect_hardware_gpu() -> Option<GpuAdapterInfo> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
    };
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1().ok()? };
    let mut best: Option<GpuAdapterInfo> = None;
    for idx in 0..16u32 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(idx) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if (desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32)) != 0 {
            continue;
        }
        let dedicated_vram_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);
        let len = desc
            .Description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..len])
            .trim()
            .to_string();
        if best
            .as_ref()
            .is_none_or(|b| dedicated_vram_mb > b.dedicated_vram_mb)
        {
            best = Some(GpuAdapterInfo {
                device_id: idx as i32,
                name,
                dedicated_vram_mb,
            });
        }
    }
    best
}

#[cfg(not(target_os = "windows"))]
fn detect_hardware_gpu() -> Option<GpuAdapterInfo> {
    #[cfg(feature = "cuda")]
    {
        Some(GpuAdapterInfo {
            device_id: 0,
            name: "CUDA GPU".to_string(),
            dedicated_vram_mb: 4096,
        })
    }
    #[cfg(not(feature = "cuda"))]
    {
        None
    }
}

fn build_ocr_pipeline(profile: &OcrVramProfile) -> anyhow::Result<OAROCR> {
    let mut builder = OAROCRBuilder::new(DET_MODEL.to_vec(), REC_MODEL.to_vec(), "")
        .character_dict_content(LATIN_DICT)
        .image_batch_size(profile.image_batch_size)
        .region_batch_size(profile.region_batch_size);

    match profile.accelerator {
        OcrAccelerator::Cpu => {
            builder = builder.ort_session(OrtSessionConfig::new());
        }
        OcrAccelerator::DirectMl => {
            // DirectML requires sequential execution and disabled memory patterns in ORT.
            let cfg = OrtSessionConfig::new()
                .with_execution_providers(vec![
                    OrtExecutionProvider::DirectML {
                        device_id: profile.device_id,
                    },
                    OrtExecutionProvider::CPU,
                ])
                .with_parallel_execution(false)
                .with_memory_pattern(false);
            let budget_bytes = (profile.vram_budget_mb as usize).saturating_mul(1024 * 1024);
            builder = builder.ort_session(cfg).gpu_memory_budget(budget_bytes);
        }
        OcrAccelerator::Cuda => {
            let budget_bytes = (profile.vram_budget_mb as usize).saturating_mul(1024 * 1024);
            let cfg = OrtSessionConfig::new()
                .with_execution_providers(vec![
                    OrtExecutionProvider::CUDA {
                        device_id: profile.device_id,
                        gpu_mem_limit: Some(budget_bytes),
                        arena_extend_strategy: Some("SameAsRequested".into()),
                        cudnn_conv_algo_search: None,
                        cudnn_conv_use_max_workspace: Some(false),
                    },
                    OrtExecutionProvider::CPU,
                ])
                .with_arena_shrinkage(true);
            builder = builder.ort_session(cfg).gpu_memory_budget(budget_bytes);
        }
    }

    Ok(builder.build()?)
}

/// Embedded PaddleOCR engine (`PP-OCRv5_mobile_det` + `latin_pp-ocrv5_mobile_rec`)
/// with DirectML/CUDA VRAM partitioning, safe CPU fallback, and region pixel-hash caching.
pub struct TftOcrEngine {
    pipeline: OAROCR,
    vram_profile: OcrVramProfile,
    cache: Mutex<HashMap<&'static str, (u64, String)>>,
}

impl TftOcrEngine {
    pub fn new() -> anyhow::Result<Self> {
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

        let (pipeline, vram_profile) = match build_ocr_pipeline(&profile) {
            Ok(pipeline) => (pipeline, profile),
            Err(err) if profile.accelerator != OcrAccelerator::Cpu => {
                eprintln!(
                    "GPU OCR init failed ({}); falling back to CPU: {err:#}",
                    profile.label()
                );
                let cpu_profile = OcrVramProfile::cpu();
                (build_ocr_pipeline(&cpu_profile)?, cpu_profile)
            }
            Err(err) => return Err(err),
        };

        Ok(Self {
            pipeline,
            vram_profile,
            cache: Mutex::new(HashMap::new()),
        })
    }

    pub fn vram_profile(&self) -> &OcrVramProfile {
        &self.vram_profile
    }

    pub fn backend_label(&self) -> String {
        self.vram_profile.label()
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

    /// Fast augment-only OCR pass: scans ONLY the 3 augment title crops (`aug_0..2`),
    /// skipping stage/gold/level/traits/inspect/shop for sub-100ms modal reaction.
    pub fn scan_augments_fast(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
    ) -> anyhow::Result<HudOcrResult> {
        self.scan_selected_regions(frame, cal, false, false, false, true)
    }

    pub fn scan_live_frame(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
        force_augments: bool,
    ) -> anyhow::Result<HudOcrResult> {
        self.scan_live_frame_with_opts(frame, cal, force_augments, true, true)
    }

    /// Live-frame OCR that skips `gold`/`level` crops when Riot Live Client API already provided
    /// exact values, and only scans the 3 augment boxes (never re-scanning base regions) on augment rounds.
    pub fn scan_live_frame_with_opts(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
        force_augments: bool,
        include_gold: bool,
        include_level: bool,
    ) -> anyhow::Result<HudOcrResult> {
        let started = Instant::now();
        let mut result =
            self.scan_selected_regions(frame, cal, true, include_gold, include_level, false)?;
        if force_augments
            || result
                .round
                .is_some_and(|r| matches!((r.stage, r.round), (2, 1) | (3, 2) | (4, 2)))
        {
            let augments = self.scan_selected_regions(frame, cal, false, false, false, true)?;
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
        self.scan_selected_regions(frame, cal, true, true, true, include_augments)
    }

    fn scan_selected_regions(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
        include_base: bool,
        include_gold: bool,
        include_level: bool,
        include_augments: bool,
    ) -> anyhow::Result<HudOcrResult> {
        let started = Instant::now();
        cal.validate()?;
        anyhow::ensure!(
            frame.width() >= 16 && frame.height() >= 16,
            "Captured frame is too small"
        );
        let mut keys = Vec::with_capacity(13);
        if include_base {
            keys.push(("stage", cal.stage));
            if include_gold {
                keys.push(("gold", cal.gold));
            }
            if include_level {
                keys.push(("level", cal.level));
            }
            keys.push(("traits", cal.trait_panel));
            keys.push(("inspect", cal.inspect_panel));
            keys.push(("shop_0", cal.shop_slots[0]));
            keys.push(("shop_1", cal.shop_slots[1]));
            keys.push(("shop_2", cal.shop_slots[2]));
            keys.push(("shop_3", cal.shop_slots[3]));
            keys.push(("shop_4", cal.shop_slots[4]));
        }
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
                let anchor = match key {
                    "traits" => HudAnchor::Left,
                    "inspect" => HudAnchor::Right,
                    _ => HudAnchor::Center,
                };
                let Some(crop) = crop_region_anchored(frame, rect, cal, anchor) else {
                    continue;
                };
                let hash = perceptual_crop_hash(&crop);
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
                let text = if key == "traits" || key == "inspect" {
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

/// Upscale small HUD crops and add a dark padding border so PP-OCRv5 DBNet
/// reliably detects tight single-line labels without bicubic/clone overhead.
pub fn prepare_hud_crop(crop: &RgbaImage) -> anyhow::Result<RgbImage> {
    anyhow::ensure!(crop.width() > 0 && crop.height() > 0, "OCR crop is empty");
    // Tall multi-line panels (Trait Tracker / 8-player sidebar) need modest upscale,
    // while tight single-line labels use 2.2x bilinear upscale for fast, crisp detection.
    let target_scale: f64 = if crop.height() > 120 { 1.4 } else { 2.2 };
    let scale = target_scale.min(2048.0 / crop.width().max(crop.height()) as f64);
    let w = (crop.width() as f64 * scale).round().max(96.0) as u32;
    let h = (crop.height() as f64 * scale).round().max(48.0) as u32;
    let resized = imageops::resize(crop, w, h, imageops::FilterType::Triangle);

    let pad = 16u32;
    let mut canvas = RgbImage::from_pixel(w + pad * 2, h + pad * 2, Rgb([12, 16, 24]));
    for y in 0..h {
        for x in 0..w {
            let [r, g, b, _] = resized.get_pixel(x, y).0;
            canvas.put_pixel(x + pad, y + pad, Rgb([r, g, b]));
        }
    }
    Ok(canvas)
}

/// Quantized luminance FNV-1a hash: ignores 1-4 LSB animated-3D background shimmer
/// behind translucent TFT panels while immediately catching real glyph/number changes.
fn perceptual_crop_hash(crop: &RgbaImage) -> u64 {
    let w = crop.width();
    let h = crop.height();
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in w.to_le_bytes().into_iter().chain(h.to_le_bytes()) {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let step: u32 = if (w as u64) * (h as u64) > 8192 { 2 } else { 1 };
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let [r, g, b, _] = crop.get_pixel(x, y).0;
            let luma = ((r as u32) * 77 + (g as u32) * 150 + (b as u32) * 29) >> 8;
            // 4-bit luminance bucket tolerates small background flicker without blurring glyphs.
            let bucket = (luma >> 4) as u64;
            hash ^= bucket;
            hash = hash.wrapping_mul(0x100000001b3);
            x += step;
        }
        y += step;
    }
    hash
}

/// Parse `"Vòng 3-2"`, `"3-2"`, `"3:2"`, `"Stage 4-1"`, and space-separated `"Vòng 3 2"` into `RoundInfo`.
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

    // Fallback: space-separated stage/round (e.g. `"Vòng 3 2"` when the hyphen dropped in OCR).
    if !normalized.contains('-') && !normalized.contains('/') {
        let num_tokens: Vec<&str> = normalized
            .split_whitespace()
            .filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
            .collect();
        if num_tokens.len() == 2 && num_tokens[0].len() == 1 && num_tokens[1].len() == 1 {
            let stage = num_tokens[0].as_bytes()[0] - b'0';
            let round = num_tokens[1].as_bytes()[0] - b'0';
            if (1..=9).contains(&stage) && (1..=8).contains(&round) {
                return Some(RoundInfo { stage, round });
            }
        }
    }
    None
}

/// Parse integers from noisy VN HUD labels such as `"Cấp 6"`, `"Cp 6"`, `"Vàng 48"`, `"| 46"`, `"52"`.
pub fn parse_uint_text(raw: &str, min: u8, max: u8) -> Option<u8> {
    let lower = raw.trim().to_lowercase();
    let numeric = ["cấp", "cap", "cp", "vàng", "vang", "level", "gold"].iter()
        .find_map(|label| lower.strip_prefix(label)).unwrap_or(&lower);
    let mut fallback: Option<&str> = None;
    let mut picked: Option<&str> = None;
    let mut has_other_alpha = false;
    for tok in numeric.split(|c: char| !c.is_alphanumeric() && !matches!(c, '|' | '-' | '+' | '/')) {
        if tok.is_empty() {
            continue;
        }
        let valid = !tok.chars().all(|c| c == '|')
            && tok.chars().all(|c| c.is_ascii_digit() || matches!(c, 'o' | 'l' | 'i' | '|'));
        if !valid {
            if tok.chars().any(char::is_alphabetic) {
                has_other_alpha = true;
            }
            continue;
        }
        if tok.chars().any(|c| c.is_ascii_digit()) {
            picked = Some(tok);
            break;
        }
        if fallback.is_none() {
            fallback = Some(tok);
        }
    }
    let token = picked.or_else(|| fallback.filter(|_| !has_other_alpha))?;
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
        assert_ne!(perceptual_crop_hash(&wide), perceptual_crop_hash(&tall));
        // Minor +/-3 background luminance jitter stays in the same cache bucket, while glyph changes miss.
        let base = RgbaImage::from_pixel(40, 20, image::Rgba([20, 22, 24, 255]));
        let jittered = RgbaImage::from_pixel(40, 20, image::Rgba([22, 24, 26, 255]));
        assert_eq!(perceptual_crop_hash(&base), perceptual_crop_hash(&jittered));
        let mut with_text = base.clone();
        with_text.put_pixel(10, 10, image::Rgba([240, 240, 240, 255]));
        assert_ne!(perceptual_crop_hash(&base), perceptual_crop_hash(&with_text));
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

    #[test]
    fn vram_partition_tiers_budget_gpu_safely_and_respect_overrides() {
        // No GPU or tiny iGPU (< 1536 MiB) stays on CPU so TFT is never starved.
        assert_eq!(
            plan_vram_profile(None, None, None, true, false),
            OcrVramProfile::cpu()
        );
        let tiny = GpuAdapterInfo {
            device_id: 0,
            name: "Intel UHD".into(),
            dedicated_vram_mb: 512,
        };
        assert_eq!(
            plan_vram_profile(Some(&tiny), None, None, true, false),
            OcrVramProfile::cpu()
        );

        // 2 GB GPU -> conservative 384 MiB budget, 1x4 batches
        let g2 = GpuAdapterInfo {
            device_id: 0,
            name: "GTX 1050".into(),
            dedicated_vram_mb: 2048,
        };
        let p2 = plan_vram_profile(Some(&g2), None, None, true, false);
        assert_eq!(p2.accelerator, OcrAccelerator::DirectMl);
        assert_eq!((p2.vram_budget_mb, p2.image_batch_size, p2.region_batch_size), (384, 1, 4));

        // 4 GB GPU (T1200 / GTX 1650) -> 819 MiB (~20%), 2x8 batches
        let g4 = GpuAdapterInfo {
            device_id: 0,
            name: "NVIDIA T1200".into(),
            dedicated_vram_mb: 4096,
        };
        let p4 = plan_vram_profile(Some(&g4), None, None, true, false);
        assert_eq!((p4.vram_budget_mb, p4.image_batch_size, p4.region_batch_size), (819, 2, 8));

        // 6 GB GPU -> capped at 1024 MiB, 2x8 batches
        let g6 = GpuAdapterInfo {
            device_id: 0,
            name: "RTX 3060 Laptop".into(),
            dedicated_vram_mb: 6144,
        };
        let p6 = plan_vram_profile(Some(&g6), None, None, true, false);
        assert_eq!((p6.vram_budget_mb, p6.image_batch_size, p6.region_batch_size), (1024, 2, 8));

        // 8 GB+ GPU -> 2048 MiB, 4x16 batches
        let g8 = GpuAdapterInfo {
            device_id: 0,
            name: "RTX 4060".into(),
            dedicated_vram_mb: 8192,
        };
        let p8 = plan_vram_profile(Some(&g8), None, None, true, false);
        assert_eq!((p8.vram_budget_mb, p8.image_batch_size, p8.region_batch_size), (2048, 4, 16));

        // Explicit CPU override beats GPU
        assert_eq!(
            plan_vram_profile(Some(&g8), Some("cpu"), None, true, false),
            OcrVramProfile::cpu()
        );

        // Explicit gpu:<id> + VRAM cap override
        let ov = plan_vram_profile(Some(&g8), Some("gpu:1"), Some(512), true, false);
        assert_eq!(ov.device_id, Some(1));
        assert_eq!((ov.vram_budget_mb, ov.image_batch_size, ov.region_batch_size), (512, 2, 8));
        assert!(ov.label().contains("DirectML GPU #1"));
    }
}
