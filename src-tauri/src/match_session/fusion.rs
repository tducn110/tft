use super::*;

pub struct ObservationInputs<'a> {
    pub now_ms: u64,
    pub live_round: Option<RoundInfo>,
    pub ocr_round: Option<RoundInfo>,
    pub raw_stage_text: &'a str,
    pub live_gold: Option<u8>,
    pub ocr_gold: Option<u8>,
    pub raw_gold_text: &'a str,
    pub live_level: Option<u8>,
    pub ocr_level: Option<u8>,
    pub raw_level_text: &'a str,
    pub ocr_xp: Option<(u8, u8)>,
    pub raw_xp_text: &'a str,
    pub self_hp: Option<u8>,
    pub self_hp_source: ObservationSource,
}

impl MatchSession {
    pub fn fuse_observations(&mut self, input: &ObservationInputs<'_>) -> CoreObservations {
        let fid = self.frame_id;
        let round = if let Some(r) = input.ocr_round {
            let needs_confirm = self
                .last_observations
                .round
                .value
                .is_some_and(|prev| !is_plausible_round_transition(prev, r));
            if needs_confirm {
                if self.pending_ocr_round == Some(r) {
                    self.pending_ocr_round = None;
                    Observation::observed(r, ObservationSource::Ocr, None, input.now_ms, fid)
                } else {
                    self.pending_ocr_round = Some(r);
                    Observation::carry_forward(
                        &self.last_observations.round,
                        input.now_ms,
                        fid,
                        self.tuning.round_stale_ttl_ms,
                    )
                }
            } else {
                self.pending_ocr_round = None;
                Observation::observed(r, ObservationSource::Ocr, None, input.now_ms, fid)
            }
        } else if let Some(r) = input.live_round {
            self.pending_ocr_round = None;
            Observation::estimated(r, ObservationSource::Estimated, None, input.now_ms, fid)
        } else {
            self.pending_ocr_round = None;
            carry_or_invalid(
                &self.last_observations.round,
                input.raw_stage_text,
                input.now_ms,
                fid,
                self.tuning.round_stale_ttl_ms,
            )
        };

        let gold = if let Some(g) = input.live_gold {
            self.pending_ocr_gold = None;
            Observation::observed(g, ObservationSource::LiveClientApi, None, input.now_ms, fid)
        } else if let Some(g) = input.ocr_gold {
            let needs_confirm = self
                .last_observations
                .gold
                .value
                .is_some_and(|prev| g.abs_diff(prev) > self.tuning.gold_jump_confirm);
            if needs_confirm {
                if self.pending_ocr_gold == Some(g) {
                    self.pending_ocr_gold = None;
                    Observation::observed(g, ObservationSource::Ocr, None, input.now_ms, fid)
                } else {
                    self.pending_ocr_gold = Some(g);
                    Observation::carry_forward(
                        &self.last_observations.gold,
                        input.now_ms,
                        fid,
                        self.tuning.gold_stale_ttl_ms,
                    )
                }
            } else {
                self.pending_ocr_gold = None;
                Observation::observed(g, ObservationSource::Ocr, None, input.now_ms, fid)
            }
        } else {
            self.pending_ocr_gold = None;
            carry_or_invalid(
                &self.last_observations.gold,
                input.raw_gold_text,
                input.now_ms,
                fid,
                self.tuning.gold_stale_ttl_ms,
            )
        };

        let hp = if let Some(h) = input.self_hp {
            Observation::observed(h, input.self_hp_source, None, input.now_ms, fid)
        } else {
            Observation::carry_forward(
                &self.last_observations.hp,
                input.now_ms,
                fid,
                self.tuning.hp_stale_ttl_ms,
            )
        };

        let level = if let Some(l) = input.live_level {
            self.pending_ocr_level = None;
            Observation::observed(l, ObservationSource::LiveClientApi, None, input.now_ms, fid)
        } else if let Some(l) = input.ocr_level {
            let needs_confirm = self.last_observations.level.value.is_some_and(|prev| {
                l < prev || l > prev.saturating_add(self.tuning.level_jump_confirm)
            });
            if needs_confirm {
                if self.pending_ocr_level == Some(l) {
                    self.pending_ocr_level = None;
                    Observation::observed(l, ObservationSource::Ocr, None, input.now_ms, fid)
                } else {
                    self.pending_ocr_level = Some(l);
                    Observation::carry_forward(
                        &self.last_observations.level,
                        input.now_ms,
                        fid,
                        self.tuning.level_stale_ttl_ms,
                    )
                }
            } else {
                self.pending_ocr_level = None;
                Observation::observed(l, ObservationSource::Ocr, None, input.now_ms, fid)
            }
        } else {
            self.pending_ocr_level = None;
            carry_or_invalid(
                &self.last_observations.level,
                input.raw_level_text,
                input.now_ms,
                fid,
                self.tuning.level_stale_ttl_ms,
            )
        };

        let xp = if let Some(x) = input.ocr_xp {
            Observation::observed(x, ObservationSource::Ocr, None, input.now_ms, fid)
        } else {
            carry_or_invalid(
                &self.last_observations.xp,
                input.raw_xp_text,
                input.now_ms,
                fid,
                self.tuning.xp_stale_ttl_ms,
            )
        };

        CoreObservations {
            round,
            gold,
            hp,
            level,
            xp,
        }
    }
}

pub(super) fn is_plausible_round_transition(prev: RoundInfo, next: RoundInfo) -> bool {
    next == prev
        || (next.stage == prev.stage && next.round == prev.round + 1)
        || (next.stage == prev.stage + 1 && next.round == 1)
}

pub(super) fn carry_or_invalid<T: Clone>(
    prev: &Observation<T>,
    raw_text: &str,
    now_ms: u64,
    frame_id: u64,
    ttl_ms: u64,
) -> Observation<T> {
    let carried = Observation::carry_forward(prev, now_ms, frame_id, ttl_ms);
    if carried.status == ObservationStatus::Unknown && !raw_text.trim().is_empty() {
        Observation::invalid(ObservationSource::Ocr, now_ms, frame_id)
    } else {
        carried
    }
}

/// Resolve the active player's HP using Live Client API first, then falling back
/// to the matching self entry in OCR right-sidebar `(name, hp)` observations (OCR-01).
pub fn resolve_self_hp(
    live_hp: Option<u8>,
    lobby_players: &[LobbyPlayer],
    sidebar_players: &[(String, Option<u8>)],
    self_riot_id: &str,
) -> (Option<u8>, ObservationSource) {
    if let Some(hp) = live_hp {
        return (Some(hp), ObservationSource::LiveClientApi);
    }
    if let Some(hp) = lobby_players.iter().find(|p| p.is_self).and_then(|p| p.hp) {
        return (Some(hp), ObservationSource::Ocr);
    }
    let self_trimmed = self_riot_id.trim();
    let self_game = self_trimmed
        .split('#')
        .next()
        .unwrap_or(self_trimmed)
        .trim();
    if !self_game.is_empty() {
        for (name, hp) in sidebar_players {
            let trimmed = name.trim();
            if let Some(val) = *hp {
                if trimmed.eq_ignore_ascii_case(self_trimmed)
                    || trimmed.eq_ignore_ascii_case(self_game)
                {
                    return (Some(val), ObservationSource::Ocr);
                }
            }
        }
    }
    (None, ObservationSource::None)
}
