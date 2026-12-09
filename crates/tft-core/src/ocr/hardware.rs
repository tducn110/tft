use super::*;

static DET_MODEL: &[u8] = include_bytes!("../../models/pp-ocrv5_mobile_det.onnx");
static REC_MODEL: &[u8] = include_bytes!("../../models/latin_pp-ocrv5_mobile_rec.onnx");
static LATIN_DICT: &str = include_str!("../../models/ppocrv5_latin_dict.txt");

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
    let device_id = forced_id
        .or_else(|| matched_adapter.map(|a| a.device_id))
        .or(Some(0));
    let adapter_name = matched_adapter.map(|a| a.name.clone());
    let total_vram_mb = matched_adapter.map(|a| a.dedicated_vram_mb).unwrap_or(4096);

    let (mut vram_budget_mb, mut image_batch_size, mut region_batch_size) = if total_vram_mb >= 8192
    {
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
pub(super) fn detect_hardware_gpu() -> Option<GpuAdapterInfo> {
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
pub(super) fn detect_hardware_gpu() -> Option<GpuAdapterInfo> {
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

pub(super) fn cpu_ort_intra_threads() -> usize {
    if let Ok(raw) = std::env::var("TFT_OCR_THREADS") {
        if let Ok(parsed) = raw.trim().parse::<usize>() {
            if parsed >= 1 {
                return parsed.min(16);
            }
        }
    }
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    (cores / 2).clamp(2, 4)
}

pub(super) fn build_ort_session_config(profile: &OcrVramProfile) -> OrtSessionConfig {
    let base = OrtSessionConfig::new().with_optimization_level(OrtGraphOptimizationLevel::Level3);
    match profile.accelerator {
        OcrAccelerator::Cpu => base
            .with_intra_threads(cpu_ort_intra_threads())
            .with_inter_threads(1)
            .with_parallel_execution(false),
        OcrAccelerator::DirectMl => {
            // DirectML requires sequential execution and disabled memory patterns in ORT.
            base.with_execution_providers(vec![
                OrtExecutionProvider::DirectML {
                    device_id: profile.device_id,
                },
                OrtExecutionProvider::CPU,
            ])
            .with_parallel_execution(false)
            .with_memory_pattern(false)
        }
        OcrAccelerator::Cuda => {
            let budget_bytes = (profile.vram_budget_mb as usize).saturating_mul(1024 * 1024);
            base.with_execution_providers(vec![
                OrtExecutionProvider::CUDA {
                    device_id: profile.device_id,
                    gpu_mem_limit: Some(budget_bytes),
                    arena_extend_strategy: Some("SameAsRequested".into()),
                    cudnn_conv_algo_search: None,
                    cudnn_conv_use_max_workspace: Some(false),
                },
                OrtExecutionProvider::CPU,
            ])
            .with_arena_shrinkage(true)
        }
    }
}

pub(super) fn build_ocr_pipeline(profile: &OcrVramProfile) -> anyhow::Result<OAROCR> {
    let cfg = build_ort_session_config(profile);
    let mut builder = OAROCRBuilder::new(DET_MODEL.to_vec(), REC_MODEL.to_vec(), "")
        .character_dict_content(LATIN_DICT)
        .image_batch_size(profile.image_batch_size)
        .region_batch_size(profile.region_batch_size)
        .text_detection_config(TextDetectionConfig {
            score_threshold: 0.3,
            box_threshold: 0.6,
            unclip_ratio: 2.0,
            max_candidates: 256,
            limit_side_len: Some(512),
            limit_type: Some(LimitType::Max),
            max_side_len: Some(1024),
        })
        .ort_session(cfg);

    if matches!(
        profile.accelerator,
        OcrAccelerator::DirectMl | OcrAccelerator::Cuda
    ) {
        let budget_bytes = (profile.vram_budget_mb as usize).saturating_mul(1024 * 1024);
        builder = builder.gpu_memory_budget(budget_bytes);
    }

    Ok(builder.build()?)
}

pub(super) fn build_line_recognizer(
    profile: &OcrVramProfile,
) -> anyhow::Result<TextRecognitionAdapter> {
    let dict: Vec<String> = LATIN_DICT.lines().map(str::to_owned).collect();
    let cfg = build_ort_session_config(profile);
    let adapter = TextRecognitionAdapterBuilder::new()
        .character_dict(dict)
        .return_word_box(false)
        .model_input_shape([3, 48, 128])
        .with_config(TextRecognitionConfig {
            score_threshold: 0.0,
        })
        .with_ort_config(cfg)
        .build(REC_MODEL.to_vec())?;
    Ok(adapter)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(
            (p2.vram_budget_mb, p2.image_batch_size, p2.region_batch_size),
            (384, 1, 4)
        );

        // 4 GB GPU (T1200 / GTX 1650) -> 819 MiB (~20%), 2x8 batches
        let g4 = GpuAdapterInfo {
            device_id: 0,
            name: "NVIDIA T1200".into(),
            dedicated_vram_mb: 4096,
        };
        let p4 = plan_vram_profile(Some(&g4), None, None, true, false);
        assert_eq!(
            (p4.vram_budget_mb, p4.image_batch_size, p4.region_batch_size),
            (819, 2, 8)
        );

        // 6 GB GPU -> capped at 1024 MiB, 2x8 batches
        let g6 = GpuAdapterInfo {
            device_id: 0,
            name: "RTX 3060 Laptop".into(),
            dedicated_vram_mb: 6144,
        };
        let p6 = plan_vram_profile(Some(&g6), None, None, true, false);
        assert_eq!(
            (p6.vram_budget_mb, p6.image_batch_size, p6.region_batch_size),
            (1024, 2, 8)
        );

        // 8 GB+ GPU -> 2048 MiB, 4x16 batches
        let g8 = GpuAdapterInfo {
            device_id: 0,
            name: "RTX 4060".into(),
            dedicated_vram_mb: 8192,
        };
        let p8 = plan_vram_profile(Some(&g8), None, None, true, false);
        assert_eq!(
            (p8.vram_budget_mb, p8.image_batch_size, p8.region_batch_size),
            (2048, 4, 16)
        );

        // Explicit CPU override beats GPU
        assert_eq!(
            plan_vram_profile(Some(&g8), Some("cpu"), None, true, false),
            OcrVramProfile::cpu()
        );

        // Explicit gpu:<id> + VRAM cap override
        let ov = plan_vram_profile(Some(&g8), Some("gpu:1"), Some(512), true, false);
        assert_eq!(ov.device_id, Some(1));
        assert_eq!(
            (ov.vram_budget_mb, ov.image_batch_size, ov.region_batch_size),
            (512, 2, 8)
        );
        assert!(ov.label().contains("DirectML GPU #1"));
    }
}
