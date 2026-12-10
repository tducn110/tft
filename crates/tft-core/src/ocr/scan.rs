use super::*;
use std::sync::atomic::Ordering;

// shortcut: only the two bottom-bar offsets seen on real frames (centred, and 102 px left); upgrade to
// detecting the bar from a wide OCR strip when a third offset shows up. Tracked in ROADMAP.md.
const BOTTOM_BAR_DX_PX: [i32; 2] = [0, -102];

impl TftOcrEngine {
    /// Read Stage, Gold, Level, 5 Shop cards, and 3 Augment titles from a captured TFT window frame.
    pub fn scan_frame(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
    ) -> anyhow::Result<HudOcrResult> {
        self.scan_frame_opts(frame, cal, true)
    }

    pub fn scan_frame_resolved(
        &self,
        frame: &RgbaImage,
        layout: &ResolvedLayout,
        include_augments: bool,
    ) -> anyhow::Result<HudOcrResult> {
        self.scan_with_request(
            frame,
            layout,
            OcrScanRequest {
                include_augments,
                ..OcrScanRequest::default()
            },
        )
    }

    /// Fast augment-only OCR pass: scans ONLY the 3 augment title crops (`aug_0..2`),
    /// skipping stage/gold/level/traits/inspect/shop for sub-100ms modal reaction.
    pub fn scan_augments_fast(
        &self,
        frame: &RgbaImage,
        cal: &HudCalibration,
    ) -> anyhow::Result<HudOcrResult> {
        let layout = ResolvedLayout::from_prior((frame.width(), frame.height()), cal)
            .ok_or_else(|| anyhow::anyhow!("Invalid calibration or frame size"))?;
        self.scan_augments_fast_resolved(frame, &layout)
    }

    pub fn scan_augments_fast_resolved(
        &self,
        frame: &RgbaImage,
        layout: &ResolvedLayout,
    ) -> anyhow::Result<HudOcrResult> {
        self.scan_with_request(
            frame,
            layout,
            OcrScanRequest {
                include_base: false,
                include_gold: false,
                include_level: false,
                include_xp: false,
                include_round_timer: false,
                include_traits: false,
                include_inspect: false,
                include_shop: false,
                include_unit_inspect: false,
                include_augments: true,
            },
        )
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
        let layout = ResolvedLayout::from_prior((frame.width(), frame.height()), cal)
            .ok_or_else(|| anyhow::anyhow!("Invalid calibration or frame size"))?;
        self.scan_live_frame_resolved(frame, &layout, force_augments, include_gold, include_level)
    }

    pub fn scan_live_frame_resolved(
        &self,
        frame: &RgbaImage,
        layout: &ResolvedLayout,
        force_augments: bool,
        include_gold: bool,
        include_level: bool,
    ) -> anyhow::Result<HudOcrResult> {
        self.scan_live_request_resolved(
            frame,
            layout,
            force_augments,
            OcrScanRequest {
                include_gold,
                include_level,
                ..OcrScanRequest::default()
            },
        )
    }

    pub fn scan_live_request_resolved(
        &self,
        frame: &RgbaImage,
        layout: &ResolvedLayout,
        force_augments: bool,
        req: OcrScanRequest,
    ) -> anyhow::Result<HudOcrResult> {
        let started = Instant::now();
        let mut result = self.scan_with_request(
            frame,
            layout,
            OcrScanRequest {
                include_augments: false,
                ..req
            },
        )?;
        if force_augments
            || result
                .round
                .is_some_and(|r| matches!((r.stage, r.round), (2, 1) | (3, 2) | (4, 2)))
        {
            let augments = self.scan_augments_fast_resolved(frame, layout)?;
            result.augment_texts = augments.augment_texts;
            result.inferred_regions += augments.inferred_regions;
            result.cache_hits += augments.cache_hits;
            result.cache_misses += augments.cache_misses;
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
        let layout = ResolvedLayout::from_prior((frame.width(), frame.height()), cal)
            .ok_or_else(|| anyhow::anyhow!("Invalid calibration or frame size"))?;
        self.scan_frame_resolved(frame, &layout, include_augments)
    }

    /// Scans with the last known bottom-bar offset; if level/xp stay unreadable, retries the other
    /// known offsets and remembers the one that reads. The bar sits at different x in different clients/frames.
    pub fn scan_with_request(
        &self,
        frame: &RgbaImage,
        layout: &ResolvedLayout,
        req: OcrScanRequest,
    ) -> anyhow::Result<HudOcrResult> {
        let known = self.bottom_dx_px.load(Ordering::Relaxed);
        let first = self.scan_once(frame, &layout.with_bottom_dx_px(known), req)?;
        let wants_bar = req.include_base && (req.include_level || req.include_xp);
        if !wants_bar || first.level.is_some() || first.xp.is_some() {
            return Ok(first);
        }
        for dx in BOTTOM_BAR_DX_PX.into_iter().filter(|&dx| dx != known) {
            let alt = self.scan_once(frame, &layout.with_bottom_dx_px(dx), req)?;
            if alt.level.is_some() || alt.xp.is_some() {
                self.bottom_dx_px.store(dx, Ordering::Relaxed);
                return Ok(alt);
            }
        }
        Ok(first)
    }

    fn scan_once(
        &self,
        frame: &RgbaImage,
        layout: &ResolvedLayout,
        req: OcrScanRequest,
    ) -> anyhow::Result<HudOcrResult> {
        let started = Instant::now();
        anyhow::ensure!(
            frame.width() >= 16 && frame.height() >= 16,
            "Captured frame is too small"
        );
        let mut keys = Vec::with_capacity(16);
        if req.include_base {
            keys.push(("stage", layout.stage));
            if req.include_gold {
                keys.push(("gold", layout.gold));
            }
            if req.include_level {
                keys.push(("level", layout.level));
            }
            if req.include_xp {
                keys.push(("xp", layout.xp));
            }
            if req.include_round_timer {
                keys.push(("round_timer", layout.round_timer));
            }
            if req.include_traits {
                keys.push(("traits", layout.trait_panel));
            }
            if req.include_inspect {
                keys.push(("inspect", layout.inspect_panel));
            }
            if req.include_unit_inspect {
                keys.push(("unit_inspect", layout.unit_inspect_panel));
            }
            if req.include_shop {
                keys.push(("shop_0", layout.shop_slots[0]));
                keys.push(("shop_1", layout.shop_slots[1]));
                keys.push(("shop_2", layout.shop_slots[2]));
                keys.push(("shop_3", layout.shop_slots[3]));
                keys.push(("shop_4", layout.shop_slots[4]));
            }
        }
        if req.include_augments {
            keys.push(("aug_0", layout.augment_slots[0]));
            keys.push(("aug_1", layout.augment_slots[1]));
            keys.push(("aug_2", layout.augment_slots[2]));
        }

        let mut resolved: HashMap<&'static str, String> = HashMap::with_capacity(keys.len());
        let mut pending_lines = Vec::new();
        let mut pending_panels = Vec::new();
        let mut cache_updates: Vec<(&'static str, CropFingerprint, String)> = Vec::new();
        let mut cross_updates: Vec<(&'static str, CropFingerprint, String)> = Vec::new();
        let mut cache_hits = 0usize;

        {
            let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            let cross = self.cross_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (key, rect) in keys {
                let Some(sub) = layout.view(frame, rect) else {
                    continue;
                };
                let fp = compute_crop_fingerprint(&*sub);
                if let Some((prev_fp, prev_text)) = cache.get(key) {
                    if fingerprint_matches(prev_fp, &fp, &self.tuning) {
                        resolved.insert(key, prev_text.clone());
                        cache_hits += 1;
                        continue;
                    }
                }
                if !fp.has_text_signal(&self.tuning) {
                    cache_updates.push((key, fp, String::new()));
                    resolved.insert(key, String::new());
                    continue;
                }
                if let Some(group) = cross_cache_group(key) {
                    if let Some(entries) = cross.get(group) {
                        if let Some((_, cached_text)) = entries.iter().rev().find(|(prev_fp, _)| {
                            fingerprint_matches_strict(prev_fp, &fp, &self.tuning)
                        }) {
                            cache_updates.push((key, fp, cached_text.clone()));
                            resolved.insert(key, cached_text.clone());
                            cache_hits += 1;
                            continue;
                        }
                    }
                }
                if is_single_line_key(key) {
                    let line_img = extract_single_line_rgb(&*sub);
                    pending_lines.push((key, fp, rect, line_img));
                } else {
                    pending_panels.push((key, fp, prepare_hud_crop_view(&*sub)?));
                }
            }
        }

        let inferred_regions = pending_lines.len() + pending_panels.len();
        let cache_misses = inferred_regions;

        if !pending_lines.is_empty() {
            let line_imgs: Vec<RgbImage> = pending_lines
                .iter()
                .map(|(_, _, _, img)| img.clone())
                .collect();
            let batch_size = self.vram_profile.region_batch_size.max(8);
            match self.recognizer.read_lines(
                &line_imgs,
                RecognitionPreprocessing::Standard,
                CtcDecoding::Standard,
                batch_size,
            ) {
                Ok(readings) if readings.len() == pending_lines.len() => {
                    for ((key, fp, rect, _), reading) in
                        pending_lines.into_iter().zip(readings.into_iter())
                    {
                        let text = reading.text.trim().to_string();
                        if single_line_needs_dbnet_fallback(
                            key,
                            &text,
                            reading.confidence,
                            &self.tuning,
                        ) {
                            if let Some(sub) = layout.view(frame, rect) {
                                pending_panels.push((key, fp, prepare_hud_crop_view(&*sub)?));
                            } else {
                                if can_promote_to_cross_cache(key, &text, &self.tuning) {
                                    cross_updates.push((key, fp.clone(), text.clone()));
                                }
                                cache_updates.push((key, fp, text.clone()));
                                resolved.insert(key, text);
                            }
                        } else {
                            if can_promote_to_cross_cache(key, &text, &self.tuning) {
                                cross_updates.push((key, fp.clone(), text.clone()));
                            }
                            cache_updates.push((key, fp, text.clone()));
                            resolved.insert(key, text);
                        }
                    }
                }
                _ => {
                    for (key, fp, rect, _) in pending_lines {
                        if let Some(sub) = layout.view(frame, rect) {
                            pending_panels.push((key, fp, prepare_hud_crop_view(&*sub)?));
                        }
                    }
                }
            }
        }

        if !pending_panels.is_empty() {
            let panel_imgs: Vec<RgbImage> = pending_panels
                .iter()
                .map(|(_, _, img)| img.clone())
                .collect();
            let preds = self.pipeline.predict(panel_imgs)?;
            anyhow::ensure!(
                preds.len() == pending_panels.len(),
                "OCR returned an incomplete batch"
            );
            for ((key, fp, _), pred) in pending_panels.into_iter().zip(preds.into_iter()) {
                let text = if key == "traits" || key == "inspect" || key == "unit_inspect" {
                    pred.all_text().join("\n").trim().to_string()
                } else {
                    pred.all_text().join(" ").trim().to_string()
                };
                if can_promote_to_cross_cache(key, &text, &self.tuning) {
                    cross_updates.push((key, fp.clone(), text.clone()));
                }
                cache_updates.push((key, fp, text.clone()));
                resolved.insert(key, text);
            }
        }

        if !cache_updates.is_empty() {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            for (key, fp, text) in cache_updates {
                cache.insert(key, (fp, text));
            }
        }
        if !cross_updates.is_empty() {
            let mut cross = self.cross_cache.lock().unwrap_or_else(|e| e.into_inner());
            for (key, fp, text) in cross_updates {
                if let Some(group) = cross_cache_group(key) {
                    let entries = cross.entry(group).or_default();
                    if !entries
                        .iter()
                        .any(|(prev_fp, _)| fingerprint_matches_strict(prev_fp, &fp, &self.tuning))
                    {
                        if entries.len() >= 128 {
                            entries.remove(0);
                        }
                        entries.push((fp, text));
                    }
                }
            }
        }

        let round = resolved.get("stage").and_then(|s| parse_stage_text(s));
        let gold = resolved
            .get("gold")
            .and_then(|s| parse_uint_text(s, 0, 255));
        let level = resolved
            .get("level")
            .and_then(|s| parse_uint_text(s, 1, MAX_LEVEL));
        let xp = resolved.get("xp").and_then(|s| parse_xp_text(s));
        let round_timer_secs = resolved
            .get("round_timer")
            .and_then(|s| parse_timer_text(s));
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
            xp_text: resolved.remove("xp").unwrap_or_default(),
            round_timer_text: resolved.remove("round_timer").unwrap_or_default(),
            trait_text: resolved.remove("traits").unwrap_or_default(),
            inspect_text: resolved.remove("inspect").unwrap_or_default(),
            unit_inspect_text: resolved.remove("unit_inspect").unwrap_or_default(),
            round,
            gold,
            level,
            xp,
            round_timer_secs,
            shop_texts,
            augment_texts,
            latency_ms: started.elapsed().as_millis() as u64,
            inferred_regions,
            cache_hits,
            cache_misses,
        })
    }
}
