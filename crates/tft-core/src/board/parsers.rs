use crate::data::{TftCatalog, normalize_vi_text, ocr_similarity_score};
use crate::types::{InspectedUnit, ObservedItem, ObservedTrait};
use std::collections::{BTreeMap, BTreeSet};

/// Parse Vietnamese Trait Tracker OCR text (e.g. `"4 K/DA\n2 Biên Đạo\n3/6 Pháp Sư"` or multi-line
/// `PP-OCRv5` pairs like `"Biên Đạo\n|/2"`) against known Set 19 traits.
pub fn parse_trait_panel_text(raw: &str, catalog: &TftCatalog) -> Vec<ObservedTrait> {
    if raw.trim().is_empty() {
        return Vec::new();
    }

    let mut traits_by_norm: Vec<(String, &crate::types::TraitInfo)> = catalog
        .dataset
        .traits
        .iter()
        .map(|t| (normalize_vi_text(&t.name), t))
        .filter(|(n, _)| n.len() >= 2)
        .collect();
    // Match longer trait names first so `"True Damage"` wins before substrings.
    traits_by_norm.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    // Normalize spaced pipe separators while preserving tokens like `"|/2"`.
    let cleaned = raw.replace(" | ", "\n");
    let segments: Vec<&str> = cleaned
        .split(['\n', '•', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    let mut matched_indices: Vec<(usize, &crate::types::TraitInfo)> = Vec::new();
    let mut is_trait_seg = vec![false; segments.len()];
    for (idx, seg) in segments.iter().enumerate() {
        let norm_seg = normalize_vi_text(seg);
        if norm_seg.len() < 2 {
            continue;
        }
        let mut matched_any = false;
        for (norm_trait, info) in &traits_by_norm {
            if norm_trait.len() >= 3 && norm_seg.contains(norm_trait.as_str())
                || norm_seg == *norm_trait
            {
                matched_any = true;
                is_trait_seg[idx] = true;
                matched_indices.push((idx, info));
            }
        }
        if !matched_any {
            let alpha_seg = norm_seg.trim_start_matches(|c: char| c.is_ascii_digit());
            if alpha_seg.chars().count() >= 4 {
                if let Some(info) = best_unique_fuzzy_match(&traits_by_norm, alpha_seg, 0.80) {
                    is_trait_seg[idx] = true;
                    matched_indices.push((idx, info));
                }
            }
        }
    }

    let mut found: BTreeMap<String, ObservedTrait> = BTreeMap::new();
    let mut consumed = vec![false; segments.len()];
    for (idx, info) in matched_indices {
        let count = if let Some(c) = extract_trait_count(segments[idx]) {
            consumed[idx] = true;
            Some(c)
        } else if idx + 1 < segments.len() && !is_trait_seg[idx + 1] && !consumed[idx + 1] {
            consumed[idx + 1] = true;
            extract_trait_count(segments[idx + 1])
        } else if let Some(prev) = idx.checked_sub(1) {
            if !is_trait_seg[prev] && !consumed[prev] {
                consumed[prev] = true;
                extract_trait_count(segments[prev])
            } else {
                None
            }
        } else {
            None
        };
        found
            .entry(info.id.clone())
            .or_insert_with(|| ObservedTrait {
                id: info.id.clone(),
                name: info.name.clone(),
                icon_url: info.icon_url.clone(),
                count,
            });
    }

    found.into_values().collect()
}

fn best_unique_fuzzy_match<'a, T>(
    candidates: &[(String, &'a T)],
    query_norm: &str,
    min_score: f32,
) -> Option<&'a T> {
    let mut best: Option<(&T, f32)> = None;
    let mut ambiguous = false;
    for (norm, item) in candidates {
        if norm.chars().count() < 4 {
            continue;
        }
        let score = ocr_similarity_score(query_norm, norm);
        if score >= min_score && best.is_none_or(|(_, b)| score > b + 1e-6) {
            best = Some((*item, score));
            ambiguous = false;
        } else if best.is_some_and(|(_, b)| (score - b).abs() <= 1e-6) {
            ambiguous = true;
        }
    }
    best.filter(|_| !ambiguous).map(|(item, _)| item)
}

fn extract_trait_count(segment: &str) -> Option<u8> {
    if segment.contains('>') {
        return None;
    }
    for token in segment.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '/' | '|')) {
        if token.is_empty() {
            continue;
        }
        if let Some((head, tail)) = token.split_once('/') {
            let clean_tail = tail.trim();
            if !clean_tail
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit())
            {
                continue;
            }
            if matches!(head, "|" | "l" | "i" | "I" | "t" | "T") {
                return Some(1);
            }
            if let Ok(val) = head.parse::<u8>() {
                if (1..=15).contains(&val) {
                    return Some(val);
                }
            }
        } else if let Ok(val) = token.parse::<u8>() {
            if (1..=15).contains(&val) {
                return Some(val);
            }
        }
    }
    None
}

pub fn parse_inspected_unit(raw: &str, catalog: &TftCatalog) -> Option<InspectedUnit> {
    if raw.trim().is_empty() {
        return None;
    }
    let matched = catalog.match_champion(raw).or_else(|| {
        raw.split(['\n', '|'])
            .map(str::trim)
            .filter(|line| line.len() >= 2)
            .find_map(|line| catalog.match_champion(line))
    })?;
    Some(InspectedUnit {
        api_name: matched.champion.id,
        name: matched.champion.name,
        icon_url: matched.champion.icon_url,
        cost: matched.champion.cost,
    })
}

/// Extract `(player_name, hp)` entries from OCR text of the right-side 8-player lobby sidebar,
/// supporting both single-line `"Name 84"` and `PP-OCRv5` stacked `"Name\n84"` outputs.
pub fn parse_lobby_sidebar_text(raw: &str, catalog: &TftCatalog) -> Vec<(String, Option<u8>)> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    let full_norm = normalize_vi_text(raw);
    if full_norm.contains("damagedealt") || full_norm.contains("satthuong") {
        return Vec::new();
    }

    let parse_hp = |tok: &str| -> Option<u8> {
        let t = tok.trim();
        if matches!(t, "o" | "O") {
            return Some(0);
        }
        t.parse::<u8>().ok().filter(|&v| v <= 150)
    };
    let is_valid_name = |name: &str| -> bool {
        let t = name.trim();
        if t.len() < 2 || !t.chars().any(char::is_alphabetic) {
            return false;
        }
        let lower = normalize_vi_text(t);
        !matches!(
            lower.as_str(),
            "mau" | "giap" | "stvl" | "smpt" | "nangluong" | "khangphep" | "tocdanh"
        ) && catalog.match_champion(t).is_none()
    };

    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut out: Vec<(String, Option<u8>)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut idx = 0usize;

    while idx < lines.len() && out.len() < 8 {
        let trimmed = lines[idx];
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        let single_line = if tokens.len() >= 2 {
            if let Some(v) = parse_hp(tokens[tokens.len() - 1]) {
                Some((tokens[..tokens.len() - 1].join(" "), v))
            } else if let Some(v) = parse_hp(tokens[0]) {
                Some((tokens[1..].join(" "), v))
            } else {
                None
            }
        } else {
            None
        };

        if let Some((name, hp)) = single_line {
            let trimmed_name = name.trim().to_string();
            if is_valid_name(&trimmed_name) && seen.insert(normalize_vi_text(&trimmed_name)) {
                out.push((trimmed_name, Some(hp)));
            }
            idx += 1;
            continue;
        }

        if parse_hp(trimmed).is_none() && is_valid_name(trimmed) {
            if let Some(next_hp) = lines.get(idx + 1).and_then(|l| parse_hp(l)) {
                if seen.insert(normalize_vi_text(trimmed)) {
                    out.push((trimmed.to_string(), Some(next_hp)));
                }
                idx += 2;
                continue;
            }
        }
        idx += 1;
    }
    out
}

/// Extract Set 19 item names (components or completed items) recognized from OCR tooltip/inspect text.
pub fn parse_observed_items(raw: &str, catalog: &TftCatalog) -> Vec<ObservedItem> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    let mut items_by_norm: Vec<(String, &crate::types::ItemInfo)> = catalog
        .dataset
        .items
        .iter()
        .map(|it| (normalize_vi_text(&it.name), it))
        .filter(|(n, _)| n.len() >= 4)
        .collect();
    items_by_norm.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    let mut found: BTreeMap<String, ObservedItem> = BTreeMap::new();
    for segment in raw.split(['\n', '|', '•', ';']) {
        let norm_seg = normalize_vi_text(segment);
        if norm_seg.len() < 4 {
            continue;
        }
        let mut matched_any = false;
        for (norm_item, info) in &items_by_norm {
            if norm_seg.contains(norm_item.as_str()) {
                matched_any = true;
                found
                    .entry(info.id.clone())
                    .and_modify(|it| it.count = it.count.saturating_add(1))
                    .or_insert_with(|| ObservedItem {
                        id: info.id.clone(),
                        name: info.name.clone(),
                        icon_url: info.icon_url.clone(),
                        is_component: info.is_component,
                        count: 1,
                        slots: Vec::new(),
                    });
            }
        }
        if !matched_any && norm_seg.chars().count() >= 5 {
            if let Some(info) = best_unique_fuzzy_match(&items_by_norm, &norm_seg, 0.82) {
                found
                    .entry(info.id.clone())
                    .and_modify(|it| it.count = it.count.saturating_add(1))
                    .or_insert_with(|| ObservedItem {
                        id: info.id.clone(),
                        name: info.name.clone(),
                        icon_url: info.icon_url.clone(),
                        is_component: info.is_component,
                        count: 1,
                        slots: Vec::new(),
                    });
            }
        }
    }
    found.into_values().collect()
}
