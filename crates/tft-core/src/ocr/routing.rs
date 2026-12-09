use super::*;

pub(super) fn is_single_line_key(key: &str) -> bool {
    matches!(
        key,
        "stage"
            | "gold"
            | "level"
            | "xp"
            | "round_timer"
            | "shop_0"
            | "shop_1"
            | "shop_2"
            | "shop_3"
            | "shop_4"
            | "aug_0"
            | "aug_1"
            | "aug_2"
    )
}

pub(super) fn single_line_needs_dbnet_fallback(
    key: &str,
    text: &str,
    confidence: f64,
    tuning: &Tuning,
) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || confidence < tuning.ocr_min_confidence {
        return true;
    }
    match key {
        "stage" => parse_stage_text(trimmed).is_none(),
        "gold" => parse_uint_text(trimmed, 0, 255).is_none(),
        "level" => parse_uint_text(trimmed, 1, MAX_LEVEL).is_none(),
        "xp" => parse_xp_text(trimmed).is_none(),
        "round_timer" => parse_timer_text(trimmed).is_none(),
        _ if key.starts_with("shop_") => trimmed.chars().count() < tuning.shop_min_chars as usize,
        _ if key.starts_with("aug_") => {
            confidence < tuning.ocr_min_confidence_augment
                || trimmed.chars().count() < tuning.augment_min_chars as usize
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_line_fallback_predicate_catches_low_confidence_and_invalid_parses() {
        let tun = Tuning::default();
        let fallback = |k: &str, t: &str, c: f64| single_line_needs_dbnet_fallback(k, t, c, &tun);
        assert!(fallback("stage", "", 0.99));
        assert!(fallback("gold", "46", 0.50));
        assert!(fallback("stage", "blur", 0.95));
        assert!(fallback("gold", "not_num", 0.95));
        assert!(fallback("level", "99", 0.95));
        assert!(fallback("xp", "99/20", 0.95));
        assert!(fallback("round_timer", "95", 0.95));
        assert!(fallback("shop_0", "A", 0.95));
        assert!(fallback("aug_0", "Thợ Rèn", 0.75));
        assert!(fallback("aug_0", "Túi", 0.95));

        assert!(!fallback("stage", "Vòng 3-2", 0.91));
        assert!(!fallback("gold", "46", 0.92));
        assert!(!fallback("level", "6", 0.88));
        assert!(!fallback("xp", "12/20", 0.85));
        assert!(!fallback("round_timer", "28", 0.85));
        assert!(!fallback("shop_0", "Ahri", 0.80));
        assert!(!fallback("aug_0", "Túi Đồ Cỡ Đại", 0.88));
    }
}
