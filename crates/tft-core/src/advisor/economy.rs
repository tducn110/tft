use super::*;

pub(super) const INTEREST_THRESHOLDS: [u8; 5] = [10, 20, 30, 40, 50];

/// Standard TFT shop odds `[1-cost, 2-cost, 3-cost, 4-cost, 5-cost]` by level.
/// Set 19 reference: https://tftacademy.com/tools/tables/shop-odds (checked 2026-12-08).
pub fn roll_odds_for_level(level: u8) -> RollOdds {
    let lvl = level.clamp(1, MAX_LEVEL);
    let odds = match lvl {
        1 | 2 => [100, 0, 0, 0, 0],
        3 => [75, 25, 0, 0, 0],
        4 => [55, 30, 15, 0, 0],
        5 => [45, 33, 20, 2, 0],
        6 => [30, 40, 25, 5, 0],
        7 => [16, 30, 43, 10, 1],
        8 => [15, 20, 32, 30, 3],
        9 => [10, 17, 25, 33, 15],
        10 => [5, 10, 20, 40, 25],
        _ => [1, 2, 12, 50, 35],
    };
    RollOdds { level: lvl, odds }
}

/// Vietnamese economy & tempo advisor (adapted from `tft-synapse/crates/tft-advisor/src/economy_advisor.rs`).
pub fn advise_economy(state: &LiveGameState, pinned_comp: Option<&MetaComp>) -> EconomyAdvice {
    let (gold, level) = match (state.gold, state.level) {
        (Some(gold), Some(level))
            if state.connected
                && (1..=MAX_LEVEL).contains(&level)
                && state.round.is_valid()
                && state.hp != Some(0) =>
        {
            (gold, level)
        }
        _ => {
            return EconomyAdvice {
                action: EconomyAction::Save,
                action_label: "Chờ dữ liệu trận đấu".into(),
                reason: "Chưa có đủ dữ liệu hợp lệ hoặc người chơi đã bị loại".into(),
                tempo_note: String::new(),
                next_interest_threshold: 0,
                gold_to_interest: 0,
            };
        }
    };
    let (next_threshold, gold_to_interest) = next_interest_info(gold);
    let tempo_note = tempo_checkpoint(state, pinned_comp, gold, level);

    if gold >= 2 && state.hp.is_some_and(|hp| hp > 0 && hp <= 28) {
        return EconomyAdvice {
            action: EconomyAction::Stabilize,
            action_label: "Roll ổn định ngay".to_string(),
            reason: format!(
                "Máu thấp ({} HP): ưu tiên roll nâng 2★ và ghép đủ đồ giữ máu",
                state.hp.unwrap_or_default()
            ),
            tempo_note,
            next_interest_threshold: next_threshold,
            gold_to_interest,
        };
    }

    let style = pinned_comp
        .map(|c| c.style.to_lowercase())
        .unwrap_or_default();
    let is_reroll = style.contains("reroll");
    let reroll_target = if is_reroll {
        pinned_comp.and_then(reroll_target_level)
    } else {
        None
    };

    let xp_cost_note = match (state.xp_current, state.xp_needed) {
        (Some(cur), Some(need)) if cur < need => {
            let clicks = (need - cur).div_ceil(4);
            Some(format!(
                " · cần {} vàng ({cur}/{need} XP) lên cấp {}",
                clicks * 4,
                level + 1
            ))
        }
        _ => None,
    };

    if gold >= 54
        && is_reroll
        && reroll_target.is_some_and(|target| level < target)
        && state.round.stage >= 3
    {
        let target = reroll_target.unwrap_or(6);
        return EconomyAdvice {
            action: EconomyAction::LevelUp,
            action_label: format!("Đẩy cấp {target} giữ 50 vàng"),
            reason: format!(
                "Bài Reroll cần slow-roll ở cấp {target} (đang cấp {level} với {gold} vàng): mua XP trên mốc 50 vàng{}",
                xp_cost_note.as_deref().unwrap_or("")
            ),
            tempo_note,
            next_interest_threshold: next_threshold,
            gold_to_interest,
        };
    }

    if gold >= 54
        && (level < 8 || (style.contains("fast 9") && level < 9))
        && state.round.stage >= 3
        && !is_reroll
    {
        return EconomyAdvice {
            action: EconomyAction::LevelUp,
            action_label: "Mua XP giữ 50 vàng".to_string(),
            reason: format!(
                "Đang có {} vàng ở cấp {}: đẩy cấp trên mốc 50 vàng để mở tỷ lệ tướng chủ lực{}",
                gold,
                level,
                xp_cost_note.as_deref().unwrap_or("")
            ),
            tempo_note,
            next_interest_threshold: next_threshold,
            gold_to_interest,
        };
    }

    if gold >= 52 && (level >= 8 || is_reroll) {
        return EconomyAdvice {
            action: EconomyAction::Roll,
            action_label: "Slow-roll trên 50 vàng".to_string(),
            reason: format!(
                "Cấp {} với {} vàng: roll phần dư trên 50 vàng để tìm chủ lực 2★/3★",
                level, gold
            ),
            tempo_note,
            next_interest_threshold: next_threshold,
            gold_to_interest,
        };
    }

    EconomyAdvice {
        action: EconomyAction::Save,
        action_label: if gold_to_interest == 0 {
            "Giữ mốc 50 vàng".to_string()
        } else {
            format!("Tích thêm {} vàng", gold_to_interest)
        },
        reason: if gold_to_interest == 0 {
            "Đã tối đa 5 vàng lợi tức mỗi vòng".to_string()
        } else {
            format!(
                "Cần thêm {} vàng để chạm mốc lợi tức {} vàng",
                gold_to_interest, next_threshold
            )
        },
        tempo_note,
        next_interest_threshold: next_threshold,
        gold_to_interest,
    }
}

pub(super) fn next_interest_info(gold: u8) -> (u8, u8) {
    for &t in &INTEREST_THRESHOLDS {
        if gold < t {
            return (t, t - gold);
        }
    }
    (50, 0)
}

pub(super) fn reroll_target_level(comp: &MetaComp) -> Option<u8> {
    let carry_cost = comp
        .core_units
        .iter()
        .filter(|u| u.stars >= 3 && !u.items.is_empty())
        .map(|u| u.cost)
        .min()
        .or_else(|| {
            comp.core_units
                .iter()
                .filter(|u| u.stars >= 3)
                .map(|u| u.cost)
                .min()
        })?;
    Some(match carry_cost {
        0..=1 => 5,
        2 => 6,
        3 => 7,
        _ => 8,
    })
}

pub(super) fn tempo_checkpoint(
    state: &LiveGameState,
    pinned_comp: Option<&MetaComp>,
    gold: u8,
    level: u8,
) -> String {
    let style = pinned_comp
        .map(|c| c.style.to_lowercase())
        .unwrap_or_default();
    if style.contains("reroll") {
        let target = pinned_comp.and_then(reroll_target_level);
        return match (state.round.stage, target) {
            (1 | 2, _) => {
                "Bài Reroll: giữ kinh tế, không mua XP sớm trừ khi giữ chuỗi thắng".to_string()
            }
            (3, Some(t)) if level < t => {
                format!("Bài Reroll (mục tiêu cấp {t}): tích trên 50 vàng và đẩy lên cấp {t}")
            }
            (_, Some(t)) => format!("Slow-roll ở cấp {t} trên 50 vàng, đẩy cấp khi đã 3★ chủ lực"),
            (3, None) => {
                "Vòng 3-2: lên cấp 6 nếu bài cần roll 2★ 2 vàng, giữ trên 50 vàng".to_string()
            }
            _ => "Slow-roll đúng cấp mục tiêu trên 50 vàng, đẩy cấp khi đã 3★ chủ lực".to_string(),
        };
    }

    match (state.round.stage, state.round.round) {
        (2, 1) if level < 4 => {
            "Nhịp chuẩn 2-1: cân nhắc lên cấp 4 nếu có khung giữ máu".to_string()
        }
        (2, 5..=7) if level < 5 => {
            "Nhịp chuẩn 2-5: lên cấp 5 tự nhiên hoặc sau vòng đi chợ".to_string()
        }
        (3, 2) if level < 6 => "Mốc 3-2: lên cấp 6 và roll nhẹ nếu bàn quá yếu".to_string(),
        (4, 1..=2) if level < 8 => {
            "Mốc 4-1/4-2: chuẩn bị lên cấp 8 giải ngân tìm carry 4 vàng".to_string()
        }
        (4, 5..=7) | (5, 1) if style.contains("fast 9") && level < 9 => {
            "Mốc Fast 9: giữ máu và lên cấp 9 xoay quanh chủ lực 5 vàng".to_string()
        }
        _ => format!(
            "Vòng {} • Cấp {} • {} vàng",
            state.round.label(),
            level,
            gold
        ),
    }
}
