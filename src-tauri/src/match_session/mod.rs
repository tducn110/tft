use std::time::{SystemTime, UNIX_EPOCH};
use tft_core::{
    AugmentChoiceState, BoardState, CalibrationStatus, CoreObservations, LobbyPlayer, MatchPhase,
    Observation, ObservationSource, ObservationStatus, OcrScanRequest, RoundInfo, SceneKind,
    ShopSlotState, Tuning,
};

mod fusion;
mod ocr_plan;

pub use fusion::{resolve_self_hp, ObservationInputs};
pub use ocr_plan::plan_live_ocr_phase;

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Last OCR read of the round timer; the countdown shown between reads is derived from it.
#[derive(Debug, Clone)]
struct RoundTimerAnchor {
    secs: u8,
    at_ms: u64,
    round: Option<RoundInfo>,
}

#[derive(Debug, Clone)]
pub struct MatchSession {
    pub session_id: u64,
    pub frame_id: u64,
    pub phase: MatchPhase,
    pub active_game_id: Option<u64>,
    pub last_game_time_secs: f64,
    pub last_valid_round: Option<RoundInfo>,
    pub consecutive_disconnected: u32,
    pub last_observations: CoreObservations,
    pub last_self_board: BoardState,
    pub last_shop: Vec<ShopSlotState>,
    pub last_augments: Vec<AugmentChoiceState>,
    pub augment_history: Vec<String>,
    pub pending_hovered_augment: Option<String>,
    pub last_scene: SceneKind,
    tuning: Tuning,
    timer_anchor: Option<RoundTimerAnchor>,
    pending_stage_reset: bool,
    pending_ocr_round: Option<RoundInfo>,
    pending_ocr_level: Option<u8>,
    pending_ocr_gold: Option<u8>,
}

impl Default for MatchSession {
    fn default() -> Self {
        Self::new()
    }
}

impl MatchSession {
    pub fn new() -> Self {
        Self::with_tuning(Tuning::default())
    }

    pub fn with_tuning(tuning: Tuning) -> Self {
        Self {
            tuning,
            timer_anchor: None,
            session_id: 1,
            frame_id: 0,
            phase: MatchPhase::Idle,
            active_game_id: None,
            last_game_time_secs: 0.0,
            last_valid_round: None,
            consecutive_disconnected: 0,
            last_observations: CoreObservations::default(),
            last_self_board: BoardState::default(),
            last_shop: Vec::new(),
            last_augments: Vec::new(),
            augment_history: Vec::new(),
            pending_hovered_augment: None,
            last_scene: SceneKind::Unknown,
            pending_stage_reset: false,
            pending_ocr_round: None,
            pending_ocr_level: None,
            pending_ocr_gold: None,
        }
    }

    pub fn next_frame(&mut self) -> u64 {
        self.frame_id = self.frame_id.saturating_add(1);
        self.frame_id
    }

    /// Detect match boundaries beyond `stage == 1 && prev.stage >= 2`:
    /// active game ID change, game time rewind, stage regression, or reconnect after disconnect.
    pub fn detect_new_match(
        &mut self,
        connected: bool,
        active_game_id: Option<u64>,
        game_time_secs: f64,
        effective_round: Option<RoundInfo>,
    ) -> bool {
        if let (Some(prev_id), Some(curr_id)) = (self.active_game_id, active_game_id) {
            if prev_id != curr_id {
                return true;
            }
        }
        if self.last_game_time_secs >= 90.0 && game_time_secs > 0.0 && game_time_secs < 45.0 {
            return true;
        }
        let mut stage_reset_signal = false;
        if let (Some(prev_r), Some(curr_r)) = (self.last_valid_round, effective_round) {
            if curr_r.stage == 1 && prev_r.stage >= 2 && game_time_secs < 120.0 {
                if game_time_secs > 0.0 {
                    return true; // Live API clock confirms a fresh game.
                }
                stage_reset_signal = true;
            }
        }
        // Without a Live API clock one OCR frame reading stage 1 is not proof (a misread `4-2` -> `1-2`
        // would wipe the whole session), so require two consecutive frames.
        let confirmed = stage_reset_signal && self.pending_stage_reset;
        self.pending_stage_reset = stage_reset_signal && !confirmed;
        if confirmed {
            return true;
        }
        connected && self.consecutive_disconnected >= self.tuning.disconnect_reset_ticks
    }

    pub fn reset_for_new_match(&mut self, active_game_id: Option<u64>) {
        self.session_id = self.session_id.saturating_add(1);
        self.phase = MatchPhase::Attaching;
        self.active_game_id = active_game_id;
        self.last_game_time_secs = 0.0;
        self.last_valid_round = None;
        self.consecutive_disconnected = 0;
        self.last_observations = CoreObservations::default();
        self.last_self_board = BoardState::default();
        self.last_shop.clear();
        self.last_augments.clear();
        self.augment_history.clear();
        self.pending_hovered_augment = None;
        self.last_scene = SceneKind::Unknown;
        self.pending_stage_reset = false;
        self.timer_anchor = None;
        self.pending_ocr_round = None;
        self.pending_ocr_level = None;
        self.pending_ocr_gold = None;
    }

    /// Round timer for this frame: a fresh OCR read wins; between reads it counts down from the last read
    /// and becomes `None` once it reaches zero or the round changed, so it never shows a stale clock as live.
    pub fn round_timer_secs(
        &mut self,
        ocr_secs: Option<u8>,
        round: Option<RoundInfo>,
        now_ms: u64,
    ) -> Option<u8> {
        if let Some(secs) = ocr_secs {
            self.timer_anchor = Some(RoundTimerAnchor {
                secs,
                at_ms: now_ms,
                round,
            });
            return Some(secs);
        }
        let anchor = self.timer_anchor.as_ref()?;
        let elapsed = (now_ms.saturating_sub(anchor.at_ms) / 1000) as u8;
        if anchor.round != round || elapsed >= anchor.secs {
            self.timer_anchor = None;
            return None;
        }
        Some(anchor.secs - elapsed)
    }

    pub fn record_disconnect_tick(&mut self) {
        self.consecutive_disconnected = self.consecutive_disconnected.saturating_add(1);
        if self.consecutive_disconnected >= self.tuning.disconnect_reset_ticks {
            self.phase = match self.phase {
                MatchPhase::InMatch | MatchPhase::TemporarilyUnavailable => MatchPhase::MatchEnded,
                _ => MatchPhase::Idle,
            };
        } else if matches!(self.phase, MatchPhase::InMatch) {
            self.phase = MatchPhase::TemporarilyUnavailable;
        }
    }

    pub fn track_hovered_augment(&mut self, augment_name: Option<String>) {
        if let Some(name) = augment_name {
            self.pending_hovered_augment = Some(name);
        }
    }

    pub fn commit_frame(
        &mut self,
        connected: bool,
        window_attached: bool,
        calibration_status: Option<CalibrationStatus>,
        active_game_id: Option<u64>,
        game_time_secs: f64,
        observations: CoreObservations,
        self_board: Option<BoardState>,
        shop: Vec<ShopSlotState>,
        augments: Vec<AugmentChoiceState>,
    ) {
        if connected {
            self.consecutive_disconnected = 0;
        } else {
            self.record_disconnect_tick();
        }
        if let Some(id) = active_game_id {
            self.active_game_id = Some(id);
        }
        if game_time_secs > 0.0 {
            self.last_game_time_secs = game_time_secs;
        }
        if let Some(r) = observations.round.value.filter(RoundInfo::is_valid) {
            self.last_valid_round = Some(r);
        }
        self.last_observations = observations;
        if let Some(board) = self_board {
            self.last_self_board = board;
        }
        if !self.last_augments.is_empty() && augments.is_empty() {
            if let Some(chosen) = self.pending_hovered_augment.take() {
                if !self
                    .augment_history
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(&chosen))
                {
                    self.augment_history.push(chosen);
                }
            }
        }
        self.last_shop = shop;
        self.last_augments = augments;

        self.phase = if !connected && !window_attached {
            if self.consecutive_disconnected >= self.tuning.disconnect_reset_ticks {
                MatchPhase::Idle
            } else {
                self.phase
            }
        } else if self.last_observations.hp.value == Some(0) {
            MatchPhase::Eliminated
        } else if connected {
            MatchPhase::InMatch
        } else if window_attached {
            if matches!(calibration_status, Some(CalibrationStatus::Degraded)) {
                MatchPhase::Calibrating
            } else if matches!(
                self.phase,
                MatchPhase::InMatch | MatchPhase::TemporarilyUnavailable
            ) {
                MatchPhase::TemporarilyUnavailable
            } else {
                MatchPhase::Attaching
            }
        } else {
            MatchPhase::Idle
        };
    }
}

#[cfg(test)]
mod tests;
