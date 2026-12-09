use super::*;

/// Strip leading/trailing frame borders and a trailing whitespace-separated gold cost badge
/// (e.g. `"| Zed 4"` -> `"Zed"`, `"| Vi 1"` -> `"Vi"`) while preserving embedded digits (`"Ahr1"`).
pub(super) fn clean_shop_champion_text(raw: &str) -> &str {
    const TRIM_NOISE: &[char] = &[
        ' ', '\t', '\r', '\n', '|', '[', ']', '(', ')', '{', '}', '•', '·', '—', '-', ':', ';',
    ];
    let trimmed = raw.trim_matches(TRIM_NOISE);
    if let Some((prefix, tail)) = trimmed.rsplit_once(char::is_whitespace) {
        let clean_tail = tail.trim_matches(TRIM_NOISE);
        let clean_prefix = prefix.trim_end_matches(TRIM_NOISE);
        let cost_part = clean_tail
            .strip_suffix(['g', 'G', 'v', 'V'])
            .unwrap_or(clean_tail);
        if matches!(cost_part, "1" | "2" | "3" | "4" | "5")
            && clean_prefix.chars().any(char::is_alphabetic)
        {
            return clean_prefix;
        }
    }
    trimmed
}

pub(super) fn best_fuzzy_match(
    raw_ocr: &str,
    index: &[(String, usize)],
    min_score: f32,
) -> Option<(usize, f32)> {
    let query = normalize_vi_text(raw_ocr);
    if query.chars().count() < 2 || query.chars().count() > 256 {
        return None;
    }

    let mut best: Option<(usize, f32)> = None;
    let mut ambiguous = false;
    for (norm_name, idx) in index {
        let score = if norm_name == &query {
            1.0
        } else {
            ocr_similarity_score(&query, norm_name)
        };
        if score >= min_score && best.is_none_or(|(_, b)| score > b + 1e-6) {
            best = Some((*idx, score));
            ambiguous = false;
        } else if best.is_some_and(|(_, b)| (score - b).abs() <= 1e-6) {
            ambiguous = true;
        }
    }
    best.filter(|_| !ambiguous)
}

/// Strip Vietnamese diacritics, punctuation, and whitespace for OCR-tolerant matching.
pub fn normalize_vi_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.nfd() {
        let mapped = match ch {
            'đ' | 'Đ' => Some('d'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            c if c.is_alphabetic() => Some(c.to_lowercase().next().unwrap_or(c)),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
        }
    }
    out
}

/// OCR-aware normalized similarity score in `[0.0, 1.0]` over already-normalized strings.
pub fn ocr_similarity_score(a: &str, b: &str) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    if b.contains(a) || a.contains(b) {
        let min_len = a.chars().count().min(b.chars().count()) as f32;
        let max_len = a.chars().count().max(b.chars().count()) as f32;
        if min_len >= 3.0 {
            return min_len / max_len;
        }
    }
    let dist_scaled = ocr_edit_distance(a, b) as f32;
    let max_len = a.chars().count().max(b.chars().count()) as f32 * 10.0;
    (1.0 - dist_scaled / max_len).max(0.0)
}

fn ocr_sub_cost(a: char, b: char) -> usize {
    if a == b {
        return 0;
    }
    let is_confusable = matches!(
        (a, b),
        ('1', 'i')
            | ('i', '1')
            | ('1', 'l')
            | ('l', '1')
            | ('i', 'l')
            | ('l', 'i')
            | ('0', 'o')
            | ('o', '0')
            | ('5', 's')
            | ('s', '5')
    );
    if is_confusable { 2 } else { 10 }
}

fn ocr_edit_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_chars.len()).map(|j| j * 10).collect();
    let mut curr = vec![0; b_chars.len() + 1];
    for (i, &ca) in a_chars.iter().enumerate() {
        curr[0] = (i + 1) * 10;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = ocr_sub_cost(ca, cb);
            curr[j + 1] = (prev[j + 1] + 10).min(curr[j] + 10).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}
