use super::*;

/// Split `"gameName#tagLine"` into trimmed `(game_name, tag_line)`.
/// Rejects inputs missing `#`, containing multiple `#`, or with empty name/tag.
pub fn parse_riot_id(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    let (game, tag) = trimmed.split_once('#')?;
    let game = game.trim();
    let tag = tag.trim();
    if game.is_empty() || tag.is_empty() || tag.contains('#') {
        return None;
    }
    Some((game.to_string(), tag.to_string()))
}

/// Normalize and validate a Riot platform routing code (e.g. `"vn2"`, `"kr"`, `"na1"`).
pub fn normalize_platform(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Ok(DEFAULT_PLATFORM.to_string());
    }
    anyhow::ensure!(
        trimmed.len() <= 8 && trimmed.bytes().all(|b| b.is_ascii_alphanumeric()),
        "Mã máy chủ Riot không hợp lệ (ví dụ: vn2, sg2, kr, na1, euw1)"
    );
    Ok(trimmed)
}

/// Map Riot platform code to Account-v1 regional routing host.
pub fn regional_host_for_platform(platform: &str) -> &'static str {
    match platform.trim().to_ascii_lowercase().as_str() {
        "na1" | "br1" | "la1" | "la2" => "americas",
        "euw1" | "eun1" | "tr1" | "ru" | "me1" => "europe",
        "vn2" | "sg2" | "tw2" | "th2" | "ph2" | "oc1" | "kr" | "jp1" => "asia",
        _ => "asia",
    }
}

/// Map Riot platform code to `tft-match-v1` regional routing host.
/// Note: SEA platforms (`vn2`, `sg2`, `tw2`, `th2`, `ph2`, `oc1`) route to `sea`,
/// while `kr`/`jp1` route to `asia`.
pub fn match_regional_host_for_platform(platform: &str) -> &'static str {
    match platform.trim().to_ascii_lowercase().as_str() {
        "vn2" | "sg2" | "tw2" | "th2" | "ph2" | "oc1" => "sea",
        "kr" | "jp1" => "asia",
        "na1" | "br1" | "la1" | "la2" => "americas",
        "euw1" | "eun1" | "tr1" | "ru" | "me1" => "europe",
        _ => "sea",
    }
}

/// RFC 3986 path segment percent-encoding using `std` only.
pub fn percent_encode_path_segment(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

/// RFC 4648 standard Base64 encoder using `std` only (for LCU Basic auth).
pub fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
