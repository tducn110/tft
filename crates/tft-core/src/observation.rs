use crate::types::RoundInfo;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ObservationSource {
    LiveClientApi,
    Ocr,
    ComputerVision,
    Estimated,
    Inferred,
    CarryForward,
    #[default]
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ObservationStatus {
    Observed,
    Estimated,
    Inferred,
    Stale,
    #[default]
    Unknown,
    Invalid,
}

/// Typed field-level observation carrying provenance, empirical confidence,
/// timestamp, frame ID, and lifecycle status (`Observed`, `Stale`, `Unknown`, `Invalid`, ...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation<T> {
    pub value: Option<T>,
    pub source: ObservationSource,
    pub confidence: Option<f32>,
    pub observed_at_ms: u64,
    pub frame_id: u64,
    pub status: ObservationStatus,
}

impl<T> Default for Observation<T> {
    fn default() -> Self {
        Self::unknown(0, 0)
    }
}

impl<T> Observation<T> {
    pub fn unknown(observed_at_ms: u64, frame_id: u64) -> Self {
        Self {
            value: None,
            source: ObservationSource::None,
            confidence: None,
            observed_at_ms,
            frame_id,
            status: ObservationStatus::Unknown,
        }
    }

    pub fn observed(
        value: T,
        source: ObservationSource,
        confidence: Option<f32>,
        observed_at_ms: u64,
        frame_id: u64,
    ) -> Self {
        Self {
            value: Some(value),
            source,
            confidence,
            observed_at_ms,
            frame_id,
            status: ObservationStatus::Observed,
        }
    }

    pub fn estimated(
        value: T,
        source: ObservationSource,
        confidence: Option<f32>,
        observed_at_ms: u64,
        frame_id: u64,
    ) -> Self {
        Self {
            value: Some(value),
            source,
            confidence,
            observed_at_ms,
            frame_id,
            status: ObservationStatus::Estimated,
        }
    }

    pub fn inferred(
        value: T,
        source: ObservationSource,
        confidence: Option<f32>,
        observed_at_ms: u64,
        frame_id: u64,
    ) -> Self {
        Self {
            value: Some(value),
            source,
            confidence,
            observed_at_ms,
            frame_id,
            status: ObservationStatus::Inferred,
        }
    }

    pub fn invalid(source: ObservationSource, observed_at_ms: u64, frame_id: u64) -> Self {
        Self {
            value: None,
            source,
            confidence: None,
            observed_at_ms,
            frame_id,
            status: ObservationStatus::Invalid,
        }
    }
}

impl<T: Clone> Observation<T> {
    /// Carry forward a prior valid observation as `Stale` within `stale_ttl_ms`;
    /// once expired, decay cleanly to `Unknown` (`value: None`) rather than clinging forever.
    pub fn carry_forward(prev: &Self, now_ms: u64, frame_id: u64, stale_ttl_ms: u64) -> Self {
        let can_carry = prev.value.is_some()
            && !matches!(
                prev.status,
                ObservationStatus::Unknown | ObservationStatus::Invalid
            );
        if can_carry && now_ms.saturating_sub(prev.observed_at_ms) <= stale_ttl_ms {
            Self {
                value: prev.value.clone(),
                source: ObservationSource::CarryForward,
                confidence: prev.confidence,
                observed_at_ms: prev.observed_at_ms,
                frame_id,
                status: ObservationStatus::Stale,
            }
        } else {
            Self::unknown(now_ms, frame_id)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CoreObservations {
    #[serde(default)]
    pub round: Observation<RoundInfo>,
    #[serde(default)]
    pub gold: Observation<u8>,
    #[serde(default)]
    pub hp: Observation<u8>,
    #[serde(default)]
    pub level: Observation<u8>,
    #[serde(default)]
    pub xp: Observation<(u8, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MatchPhase {
    #[default]
    Idle,
    Attaching,
    Calibrating,
    InMatch,
    TemporarilyUnavailable,
    Eliminated,
    MatchEnded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SceneKind {
    #[default]
    Unknown,
    Planning,
    Combat,
    AugmentSelect,
    Transition,
    ScoutingOpponent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BoardScanStatus {
    #[default]
    Unknown,
    Detected,
    ConfirmedEmpty,
    Occluded,
    InvalidLayout,
    ViewingOpponent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BoardOwner {
    SelfBoard,
    OpponentBoard,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FramePerformance {
    pub live_api_ms: u64,
    pub capture_ms: u64,
    pub calibration_ms: u64,
    pub cv_ms: u64,
    pub ocr_ms: u64,
    pub fusion_ms: u64,
    pub total_ms: u64,
    #[serde(default)]
    pub cache_hits: usize,
    #[serde(default)]
    pub cache_misses: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observation_carry_forward_marks_stale_and_decays_after_ttl() {
        let obs = Observation::observed(39u8, ObservationSource::Ocr, None, 10_000, 1);
        let stale = Observation::carry_forward(&obs, 13_500, 2, 5_000);
        assert_eq!(stale.status, ObservationStatus::Stale);
        assert_eq!(stale.source, ObservationSource::CarryForward);
        assert_eq!(stale.value, Some(39));
        assert_eq!(stale.observed_at_ms, 10_000);
        assert_eq!(stale.frame_id, 2);

        let expired = Observation::carry_forward(&obs, 15_001, 3, 5_000);
        assert_eq!(expired.status, ObservationStatus::Unknown);
        assert_eq!(expired.value, None);
        assert_eq!(expired.frame_id, 3);

        let invalid = Observation::<u8>::invalid(ObservationSource::Ocr, 10_000, 1);
        let after_invalid = Observation::carry_forward(&invalid, 10_500, 2, 5_000);
        assert_eq!(after_invalid.status, ObservationStatus::Unknown);
        assert_eq!(after_invalid.value, None);
    }
}
