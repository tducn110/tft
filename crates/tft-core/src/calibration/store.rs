use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnchorManifestEntry {
    group: CalibrationGroup,
    name: String,
    file: String,
    expected_rect: NormalizedRect,
    anchor: HudAnchor,
    ref_height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnchorManifest {
    entries: Vec<AnchorManifestEntry>,
}

/// Export anchor crops and `manifest.json` from a captured frame & resolved layout
/// so `VisualCalibrator` can re-localize HUD panels across future frames and resolutions.
pub fn save_anchor_templates(
    dir: &Path,
    frame: &RgbaImage,
    layout: &ResolvedLayout,
) -> anyhow::Result<usize> {
    std::fs::create_dir_all(dir)?;
    let prior = HudCalibration::default();
    let specs = [
        (
            CalibrationGroup::Stage,
            "stage",
            "stage.png",
            layout.stage,
            prior.stage,
            HudAnchor::Center,
        ),
        (
            CalibrationGroup::Economy,
            "gold",
            "economy.png",
            layout.gold,
            prior.gold,
            HudAnchor::Center,
        ),
        (
            CalibrationGroup::Traits,
            "traits",
            "traits.png",
            layout.trait_panel,
            prior.trait_panel,
            HudAnchor::Left,
        ),
        (
            CalibrationGroup::Opponents,
            "inspect",
            "opponents.png",
            layout.inspect_panel,
            prior.inspect_panel,
            HudAnchor::Right,
        ),
    ];

    let mut entries = Vec::new();
    for (group, name, file, resolved_rect, expected_rect, anchor) in specs {
        let Some(crop) = layout.crop(frame, resolved_rect) else {
            continue;
        };
        if crop.width() < 4 || crop.height() < 4 {
            continue;
        }
        crop.save(dir.join(file))?;
        entries.push(AnchorManifestEntry {
            group,
            name: name.to_string(),
            file: file.to_string(),
            expected_rect,
            anchor,
            ref_height: frame.height(),
        });
    }
    let count = entries.len();
    let manifest = serde_json::to_string_pretty(&AnchorManifest { entries })?;
    std::fs::write(dir.join("manifest.json"), manifest)?;
    Ok(count)
}

/// Load persisted anchor templates from `dir/manifest.json`. Returns empty vec when absent/corrupt.
pub fn load_anchor_templates(dir: &Path) -> Vec<AnchorTemplate> {
    let manifest_path = dir.join("manifest.json");
    let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
        return Vec::new();
    };
    let Ok(manifest) = serde_json::from_str::<AnchorManifest>(&raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in manifest.entries {
        let img_path = dir.join(&entry.file);
        let Ok(img) = image::open(&img_path) else {
            continue;
        };
        if let Ok(tpl) = AnchorTemplate::from_rgba_at_height(
            entry.group,
            entry.name,
            entry.expected_rect,
            entry.anchor,
            entry.ref_height.max(64),
            &img.to_rgba8(),
        ) {
            out.push(tpl);
        }
    }
    out
}
