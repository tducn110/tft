use serde::{Deserialize, Serialize};
use std::path::Path;

/// Runtime knobs that used to be hard-coded constants. Defaults reproduce the previous behaviour exactly;
/// a `tuning.json` in the app data dir overrides them so thresholds can be adjusted from real matches
/// without rebuilding the EXE. Out-of-range values are clamped by [`Tuning::sanitized`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tuning {
    pub round_stale_ttl_ms: u64,
    pub gold_stale_ttl_ms: u64,
    pub hp_stale_ttl_ms: u64,
    pub level_stale_ttl_ms: u64,
    pub xp_stale_ttl_ms: u64,
    /// OCR gold change larger than this needs two consecutive frames to be accepted (Temporal Guard).
    pub gold_jump_confirm: u8,
    /// OCR level that drops, or rises by more than this, needs two consecutive frames.
    pub level_jump_confirm: u8,
    pub disconnect_reset_ticks: u32,
    /// A Live Client API snapshot older than this is treated as unavailable (worker died or hung).
    pub live_api_max_age_ms: u64,
    /// Planning-phase refresh period (ticks) for the heavy traits/inspect panels.
    pub panel_refresh_ticks: u64,
    pub ocr_min_confidence: f64,
    pub ocr_min_confidence_augment: f64,
    /// A crop whose luma range (max - min) is below this has no text signal and skips ONNX entirely.
    pub ocr_text_signal_min_range: u8,
    /// Per-cell / summed luma difference (largest allowed) for a crop to count as unchanged (cache hit).
    pub ocr_cache_cell_max_diff: u8,
    pub ocr_cache_sum_max_diff: u32,
    /// Stricter limits for the cross-slot cache that is reused across slots and matches.
    pub ocr_cache_strict_cell_max_diff: u8,
    pub ocr_cache_strict_sum_max_diff: u32,
    /// Frame guard: a frame must reach this peak luma and this luma contrast to be scanned at all.
    pub frame_min_peak_luma: u8,
    pub frame_min_contrast: u8,
    /// Shortest text accepted for a shop champion / augment title before it needs the DBNet fallback.
    pub shop_min_chars: u8,
    pub augment_min_chars: u8,
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            round_stale_ttl_ms: 8_000,
            gold_stale_ttl_ms: 5_000,
            hp_stale_ttl_ms: 8_000,
            level_stale_ttl_ms: 10_000,
            xp_stale_ttl_ms: 10_000,
            gold_jump_confirm: 60,
            level_jump_confirm: 2,
            disconnect_reset_ticks: 5,
            live_api_max_age_ms: 3_000,
            panel_refresh_ticks: 10,
            ocr_min_confidence: 0.72,
            ocr_min_confidence_augment: 0.80,
            ocr_text_signal_min_range: 24,
            ocr_cache_cell_max_diff: 21,
            ocr_cache_sum_max_diff: 384,
            ocr_cache_strict_cell_max_diff: 14,
            ocr_cache_strict_sum_max_diff: 256,
            frame_min_peak_luma: 28,
            frame_min_contrast: 20,
            shop_min_chars: 2,
            augment_min_chars: 4,
            offset_x: 0.0,
            offset_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
        }
    }
}

fn clamp_f32(v: f32, lo: f32, hi: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        default
    }
}

fn clamp_f64(v: f64, lo: f64, hi: f64, default: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        default
    }
}

impl Tuning {
    pub fn sanitized(mut self) -> Self {
        let d = Self::default();
        self.round_stale_ttl_ms = self.round_stale_ttl_ms.clamp(500, 120_000);
        self.gold_stale_ttl_ms = self.gold_stale_ttl_ms.clamp(500, 120_000);
        self.hp_stale_ttl_ms = self.hp_stale_ttl_ms.clamp(500, 120_000);
        self.level_stale_ttl_ms = self.level_stale_ttl_ms.clamp(500, 120_000);
        self.xp_stale_ttl_ms = self.xp_stale_ttl_ms.clamp(500, 120_000);
        self.gold_jump_confirm = self.gold_jump_confirm.max(5);
        self.level_jump_confirm = self.level_jump_confirm.clamp(1, 9);
        self.disconnect_reset_ticks = self.disconnect_reset_ticks.clamp(1, 60);
        self.live_api_max_age_ms = self.live_api_max_age_ms.clamp(1_000, 30_000);
        self.panel_refresh_ticks = self.panel_refresh_ticks.clamp(1, 120);
        self.ocr_min_confidence =
            clamp_f64(self.ocr_min_confidence, 0.3, 0.99, d.ocr_min_confidence);
        self.ocr_min_confidence_augment = clamp_f64(
            self.ocr_min_confidence_augment,
            0.3,
            0.99,
            d.ocr_min_confidence_augment,
        );
        self.ocr_text_signal_min_range = self.ocr_text_signal_min_range.clamp(1, 120);
        self.ocr_cache_cell_max_diff = self.ocr_cache_cell_max_diff.clamp(1, 80);
        self.ocr_cache_sum_max_diff = self.ocr_cache_sum_max_diff.clamp(128, 128 * 40);
        // The cross-slot cache must never be looser than the per-slot cache.
        self.ocr_cache_strict_cell_max_diff = self
            .ocr_cache_strict_cell_max_diff
            .clamp(1, self.ocr_cache_cell_max_diff);
        self.ocr_cache_strict_sum_max_diff = self
            .ocr_cache_strict_sum_max_diff
            .clamp(128, self.ocr_cache_sum_max_diff);
        self.frame_min_peak_luma = self.frame_min_peak_luma.clamp(1, 120);
        self.frame_min_contrast = self.frame_min_contrast.clamp(1, 120);
        self.shop_min_chars = self.shop_min_chars.clamp(1, 12);
        self.augment_min_chars = self.augment_min_chars.clamp(1, 24);
        self.offset_x = clamp_f32(self.offset_x, -0.2, 0.2, 0.0);
        self.offset_y = clamp_f32(self.offset_y, -0.2, 0.2, 0.0);
        self.scale_x = clamp_f32(self.scale_x, 0.5, 2.0, 1.0);
        self.scale_y = clamp_f32(self.scale_y, 0.5, 2.0, 1.0);
        self
    }

    /// Missing or unparsable file falls back to defaults; a parsable one is clamped.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Tuning>(&raw).ok())
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    /// Write the default file once so the knobs are discoverable; never overwrites a user's edits.
    pub fn write_default_if_missing(path: &Path) {
        if !path.exists() {
            let _ = crate::persistence::save_json_atomic(path, &Self::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("tft_tuning_{}_{}.json", name, std::process::id()))
    }

    #[test]
    fn defaults_match_the_previous_hard_coded_values() {
        let t = Tuning::default();
        assert_eq!(
            (
                t.round_stale_ttl_ms,
                t.gold_stale_ttl_ms,
                t.hp_stale_ttl_ms,
                t.level_stale_ttl_ms,
                t.xp_stale_ttl_ms
            ),
            (8_000, 5_000, 8_000, 10_000, 10_000)
        );
        assert_eq!(
            (
                t.gold_jump_confirm,
                t.level_jump_confirm,
                t.disconnect_reset_ticks
            ),
            (60, 2, 5)
        );
        assert_eq!(
            (
                t.ocr_min_confidence,
                t.ocr_min_confidence_augment,
                t.panel_refresh_ticks
            ),
            (0.72, 0.80, 10)
        );
        assert_eq!(
            (
                t.ocr_text_signal_min_range,
                t.ocr_cache_cell_max_diff,
                t.ocr_cache_sum_max_diff
            ),
            (24, 21, 384)
        );
        assert_eq!(
            (
                t.ocr_cache_strict_cell_max_diff,
                t.ocr_cache_strict_sum_max_diff
            ),
            (14, 256)
        );
        assert_eq!((t.frame_min_peak_luma, t.frame_min_contrast), (28, 20));
        assert_eq!((t.shop_min_chars, t.augment_min_chars), (2, 4));
        assert_eq!(
            t.clone().sanitized(),
            t,
            "defaults must already be inside the clamp ranges"
        );
    }

    #[test]
    fn load_handles_missing_corrupt_partial_and_absurd_files() {
        let missing = tmp("missing");
        let _ = std::fs::remove_file(&missing);
        assert_eq!(Tuning::load(&missing), Tuning::default());

        let corrupt = tmp("corrupt");
        std::fs::write(&corrupt, "{not json").unwrap();
        assert_eq!(Tuning::load(&corrupt), Tuning::default());

        let partial = tmp("partial");
        std::fs::write(&partial, r#"{"goldStaleTtlMs": 9000}"#).unwrap();
        let t = Tuning::load(&partial);
        assert_eq!(t.gold_stale_ttl_ms, 9_000);
        assert_eq!(
            t.round_stale_ttl_ms, 8_000,
            "unspecified keys keep defaults"
        );

        let absurd = tmp("absurd");
        std::fs::write(
            &absurd,
            r#"{"goldStaleTtlMs": 1, "levelJumpConfirm": 0, "ocrMinConfidence": 5.0, "scaleX": 0.0, "offsetX": 9.0, "panelRefreshTicks": 0}"#,
        )
        .unwrap();
        let t = Tuning::load(&absurd);
        assert_eq!(t.gold_stale_ttl_ms, 500);
        assert_eq!(t.level_jump_confirm, 1);
        assert_eq!(t.ocr_min_confidence, 0.99);
        assert_eq!(t.scale_x, 0.5);
        assert_eq!(t.offset_x, 0.2);
        assert_eq!(t.panel_refresh_ticks, 1);

        let loose_strict = tmp("loose_strict");
        std::fs::write(
            &loose_strict,
            r#"{"ocrCacheCellMaxDiff": 10, "ocrCacheStrictCellMaxDiff": 60, "ocrCacheSumMaxDiff": 200, "ocrCacheStrictSumMaxDiff": 9000}"#,
        )
        .unwrap();
        let t = Tuning::load(&loose_strict);
        assert_eq!(
            (
                t.ocr_cache_strict_cell_max_diff,
                t.ocr_cache_strict_sum_max_diff
            ),
            (10, 200)
        );
        let _ = std::fs::remove_file(&loose_strict);

        for p in [corrupt, partial, absurd] {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn write_default_if_missing_never_overwrites_user_edits() {
        let path = tmp("template");
        let _ = std::fs::remove_file(&path);
        Tuning::write_default_if_missing(&path);
        assert_eq!(Tuning::load(&path), Tuning::default());
        std::fs::write(&path, r#"{"goldStaleTtlMs": 7000}"#).unwrap();
        Tuning::write_default_if_missing(&path);
        assert_eq!(Tuning::load(&path).gold_stale_ttl_ms, 7_000);
        let _ = std::fs::remove_file(&path);
    }
}
