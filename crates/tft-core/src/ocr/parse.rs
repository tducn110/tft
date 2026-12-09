use super::*;

/// Parse XP fraction strings such as `"12/20"`, `"12 / 2O"`, `"4/6"`, returning `(current, needed)`.
pub fn parse_xp_text(raw: &str) -> Option<(u8, u8)> {
    let normalized: String = raw
        .chars()
        .map(|c| match c {
            'O' | 'o' => '0',
            'l' | 'I' | '|' => '1',
            other => other,
        })
        .collect();
    let (left, right) = normalized.split_once('/')?;
    let cur_str: String = left
        .trim_end()
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let need_str: String = right
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let cur: u16 = cur_str.parse().ok()?;
    let need: u16 = need_str.parse().ok()?;
    if need >= 2 && need <= 100 && cur < need {
        Some((cur as u8, need as u8))
    } else {
        None
    }
}

/// Parse round countdown seconds (`0..=60`) from `"28"`, `"0:28"`, or `"28s"`.
pub fn parse_timer_text(raw: &str) -> Option<u8> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let cleaned = trimmed
        .strip_suffix('s')
        .or_else(|| trimmed.strip_suffix('S'))
        .unwrap_or(trimmed)
        .trim();
    if let Some((min_part, sec_part)) = cleaned.split_once(':') {
        let mins: u16 = min_part.trim().parse().ok()?;
        let secs: u16 = sec_part.trim().parse().ok()?;
        let total = mins.saturating_mul(60).saturating_add(secs);
        return (total <= 60).then_some(total as u8);
    }
    let val: u16 = cleaned.parse().ok()?;
    (val <= 60).then_some(val as u8)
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
            if i > 0 && (bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'-') {
                continue;
            }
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
                    if (1..=8).contains(&round) && !bytes.get(j + 1).is_some_and(u8::is_ascii_digit)
                    {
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
    let numeric = ["cấp", "cap", "cp", "vàng", "vang", "level", "gold"]
        .iter()
        .find_map(|label| lower.strip_prefix(label))
        .unwrap_or(&lower);
    let mut fallback: Option<&str> = None;
    let mut picked: Option<&str> = None;
    let mut has_other_alpha = false;
    for tok in numeric.split(|c: char| !c.is_alphanumeric() && !matches!(c, '|' | '-' | '+' | '/'))
    {
        if tok.is_empty() {
            continue;
        }
        let valid = !tok.chars().all(|c| c == '|')
            && tok
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, 'o' | 'l' | 'i' | '|'));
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
    let digits: String = token
        .chars()
        .map(|c| match c {
            'o' => '0',
            'l' | 'i' | '|' => '1',
            other => other,
        })
        .collect();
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
    fn parses_xp_fractions_and_round_timers() {
        assert_eq!(parse_xp_text("12/20"), Some((12, 20)));
        assert_eq!(parse_xp_text("12 / 2O"), Some((12, 20)));
        assert_eq!(parse_xp_text("4/6"), Some((4, 6)));
        assert_eq!(parse_xp_text("25/20"), None);
        assert_eq!(parse_xp_text("garbage"), None);
        assert_eq!(parse_timer_text("28"), Some(28));
        assert_eq!(parse_timer_text("0:15"), Some(15));
        assert_eq!(parse_timer_text("28s"), Some(28));
        assert_eq!(parse_timer_text("95"), None);
    }

    #[test]
    fn parses_vietnamese_stage_gold_level() {
        assert_eq!(
            parse_stage_text("Vòng 3-2"),
            Some(RoundInfo { stage: 3, round: 2 })
        );
        assert_eq!(
            parse_stage_text("Vong 4:5"),
            Some(RoundInfo { stage: 4, round: 5 })
        );
        assert_eq!(
            parse_stage_text("l-4"),
            Some(RoundInfo { stage: 1, round: 4 })
        );
        assert_eq!(parse_uint_text("Cấp 8", 1, 10), Some(8));
        assert_eq!(parse_uint_text("Vàng 52", 0, 255), Some(52));
        assert_eq!(parse_uint_text("4O", 0, 255), Some(40));
    }
}
