use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OcrPhaseDecision {
    pub full_phase_scan: bool,
    pub req: OcrScanRequest,
}

/// Schedule OCR work by match phase: run a full HUD + panel scan at stage/round transitions
/// or when entering prep, keep dynamic self-economy/shop/XP/bench-hover checks active even during
/// `Combat`, and skip the heavy `traits`/`inspect` panels plus `round_timer` outside phase boundaries.
pub fn plan_live_ocr_phase(
    prev_round: Option<RoundInfo>,
    probe_round: Option<RoundInfo>,
    prev_scene: SceneKind,
    has_live_gold: bool,
    has_live_level: bool,
    cursor_hovering_board: bool,
    cursor_hovering_bench: bool,
    has_cached_panels: bool,
    ticks_since_full_scan: u64,
    panel_refresh_ticks: u64,
) -> OcrPhaseDecision {
    let round_changed = probe_round.is_some() && probe_round != prev_round;
    let entering_prep = matches!(
        prev_scene,
        SceneKind::Unknown | SceneKind::AugmentSelect | SceneKind::Transition
    );
    let periodic_prep_refresh =
        prev_scene == SceneKind::Planning && ticks_since_full_scan >= panel_refresh_ticks;
    let full_phase_scan =
        round_changed || entering_prep || !has_cached_panels || periodic_prep_refresh;

    let req = if full_phase_scan {
        OcrScanRequest {
            include_base: true,
            include_gold: !has_live_gold,
            include_level: !has_live_level,
            include_xp: true,
            include_round_timer: true,
            include_traits: true,
            include_inspect: true,
            include_shop: true,
            include_unit_inspect: cursor_hovering_board || cursor_hovering_bench,
            include_augments: false,
        }
    } else {
        // Shop rolls (`D`), XP buys (`F`), gold, level, and bench swaps stay active even during Combat;
        // only board hover is suppressed in Combat/ScoutingOpponent while heavy panels stay throttled.
        let include_unit_inspect = match prev_scene {
            SceneKind::Combat => cursor_hovering_bench,
            SceneKind::ScoutingOpponent => false,
            _ => cursor_hovering_board || cursor_hovering_bench,
        };
        OcrScanRequest {
            include_base: true,
            include_gold: !has_live_gold,
            include_level: !has_live_level,
            include_xp: true,
            include_round_timer: false,
            include_traits: false,
            include_inspect: false,
            include_shop: true,
            include_unit_inspect,
            include_augments: false,
        }
    };

    OcrPhaseDecision {
        full_phase_scan,
        req,
    }
}
