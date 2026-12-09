use super::*;

#[test]
fn match_session_detects_new_match_across_game_id_time_stage_and_disconnect() {
    let mut session = MatchSession::new();
    session.active_game_id = Some(100);
    session.last_game_time_secs = 420.0;
    session.last_valid_round = Some(RoundInfo { stage: 3, round: 2 });
    session.phase = MatchPhase::InMatch;

    assert!(session.detect_new_match(true, Some(101), 420.0, None));
    assert!(session.detect_new_match(true, Some(100), 12.0, None));
    // OCR-only (no Live API clock): a single stage-1 reading is a glitch, two in a row is a new match.
    let ocr_stage1 = Some(RoundInfo { stage: 1, round: 2 });
    assert!(!session.detect_new_match(true, Some(100), 0.0, ocr_stage1));
    assert!(!session.detect_new_match(
        true,
        Some(100),
        0.0,
        Some(RoundInfo { stage: 3, round: 3 })
    ));
    assert!(!session.detect_new_match(true, Some(100), 0.0, ocr_stage1));
    assert!(session.detect_new_match(true, Some(100), 0.0, ocr_stage1));
    // With a Live API clock inside the first two minutes, one frame is enough.
    let mut live = session.clone();
    live.pending_stage_reset = false;
    assert!(live.detect_new_match(true, Some(100), 30.0, ocr_stage1));
    assert!(!session.detect_new_match(
        true,
        Some(100),
        430.0,
        Some(RoundInfo { stage: 3, round: 3 })
    ));

    for _ in 0..5 {
        session.record_disconnect_tick();
    }
    assert_eq!(session.phase, MatchPhase::MatchEnded);
    assert!(session.detect_new_match(true, None, 0.0, None));

    let prev_id = session.session_id;
    session.reset_for_new_match(Some(101));
    assert_eq!(session.session_id, prev_id + 1);
    assert!(session.last_self_board.occupied_hexes.is_empty());
    assert_eq!(
        session.last_observations.gold.status,
        ObservationStatus::Unknown
    );
}

#[test]
fn observation_fusion_carries_stale_within_ttl_marks_invalid_and_falls_back_self_hp() {
    let mut session = MatchSession::new();
    session.next_frame();
    let obs1 = session.fuse_observations(&ObservationInputs {
        now_ms: 10_000,
        live_round: None,
        ocr_round: Some(RoundInfo { stage: 3, round: 2 }),
        raw_stage_text: "3-2",
        live_gold: None,
        ocr_gold: Some(39),
        raw_gold_text: "39",
        live_level: None,
        ocr_level: Some(6),
        raw_level_text: "6",
        ocr_xp: Some((12, 20)),
        raw_xp_text: "12/20",
        self_hp: Some(74),
        self_hp_source: ObservationSource::Ocr,
    });
    assert_eq!(obs1.gold.value, Some(39));
    assert_eq!(obs1.gold.status, ObservationStatus::Observed);
    assert_eq!(obs1.xp.value, Some((12, 20)));
    assert_eq!(obs1.hp.status, ObservationStatus::Observed);
    session.last_observations = obs1;

    // Occluded gold for 2s -> Stale carrying 39
    session.next_frame();
    let obs2 = session.fuse_observations(&ObservationInputs {
        now_ms: 12_000,
        live_round: Some(RoundInfo { stage: 3, round: 2 }),
        ocr_round: None,
        raw_stage_text: "",
        live_gold: None,
        ocr_gold: None,
        raw_gold_text: "",
        live_level: None,
        ocr_level: None,
        raw_level_text: "",
        ocr_xp: None,
        raw_xp_text: "",
        self_hp: None,
        self_hp_source: ObservationSource::None,
    });
    assert_eq!(obs2.round.status, ObservationStatus::Estimated);
    assert_eq!(obs2.gold.value, Some(39));
    assert_eq!(obs2.gold.status, ObservationStatus::Stale);

    // Expired after >5s with garbage OCR text -> Invalid
    session.next_frame();
    let obs3 = session.fuse_observations(&ObservationInputs {
        now_ms: 16_000,
        live_round: None,
        ocr_round: None,
        raw_stage_text: "",
        live_gold: None,
        ocr_gold: None,
        raw_gold_text: "???",
        live_level: None,
        ocr_level: None,
        raw_level_text: "",
        ocr_xp: None,
        raw_xp_text: "",
        self_hp: None,
        self_hp_source: ObservationSource::None,
    });
    assert_eq!(obs3.gold.value, None);
    assert_eq!(obs3.gold.status, ObservationStatus::Invalid);

    // Self HP fallback from OCR sidebar when Live API HP is absent (OCR-01)
    let (hp, src) = resolve_self_hp(
        None,
        &[],
        &[
            ("tducn".to_string(), Some(68)),
            ("Other".to_string(), Some(90)),
        ],
        "tducn#2111",
    );
    assert_eq!((hp, src), (Some(68), ObservationSource::Ocr));
}

fn gold_inputs(now_ms: u64, ocr_gold: Option<u8>) -> ObservationInputs<'static> {
    ObservationInputs {
        now_ms,
        live_round: None,
        ocr_round: None,
        raw_stage_text: "",
        live_gold: None,
        ocr_gold,
        raw_gold_text: "",
        live_level: None,
        ocr_level: None,
        raw_level_text: "",
        ocr_xp: None,
        raw_xp_text: "",
        self_hp: None,
        self_hp_source: ObservationSource::None,
    }
}

/// Feeds gold 46 at t=10s, then `next` at t=10.7s, and returns the gold observation of the second frame.
fn second_gold_frame(tuning: Tuning, next: Option<u8>) -> Observation<u8> {
    let mut session = MatchSession::with_tuning(tuning);
    session.next_frame();
    session.last_observations = session.fuse_observations(&gold_inputs(10_000, Some(46)));
    session.next_frame();
    session.fuse_observations(&gold_inputs(10_700, next)).gold
}

#[test]
fn round_timer_counts_down_between_reads_and_never_outlives_its_round() {
    let r32 = Some(RoundInfo { stage: 3, round: 2 });
    let r33 = Some(RoundInfo { stage: 3, round: 3 });
    let mut session = MatchSession::new();
    assert_eq!(
        session.round_timer_secs(None, r32, 1_000),
        None,
        "no read yet"
    );
    assert_eq!(session.round_timer_secs(Some(28), r32, 10_000), Some(28));
    assert_eq!(session.round_timer_secs(None, r32, 10_900), Some(28));
    assert_eq!(session.round_timer_secs(None, r32, 13_000), Some(25));
    assert_eq!(
        session.round_timer_secs(Some(20), r32, 18_000),
        Some(20),
        "a fresh read re-anchors"
    );
    // Round changed without a new read: the old clock must not carry over.
    assert_eq!(session.round_timer_secs(None, r33, 19_000), None);
    assert_eq!(
        session.round_timer_secs(None, r32, 19_500),
        None,
        "anchor was dropped"
    );
    // Expired countdown stops at None instead of wrapping or showing 0.
    session.round_timer_secs(Some(5), r32, 30_000);
    assert_eq!(session.round_timer_secs(None, r32, 35_000), None);
    // A new match clears the anchor.
    session.round_timer_secs(Some(30), r32, 40_000);
    session.reset_for_new_match(None);
    assert_eq!(session.round_timer_secs(None, r32, 41_000), None);
}

#[test]
fn tuning_overrides_change_stale_ttl_and_gold_jump_guard() {
    // Gold hidden for 700ms: default TTL (5s) keeps it Stale, a 500ms TTL decays it to Unknown.
    let default_ttl = second_gold_frame(Tuning::default(), None);
    assert_eq!(
        (default_ttl.status, default_ttl.value),
        (ObservationStatus::Stale, Some(46))
    );
    let short_ttl = second_gold_frame(
        Tuning {
            gold_stale_ttl_ms: 500,
            ..Tuning::default()
        },
        None,
    );
    assert_eq!(
        (short_ttl.status, short_ttl.value),
        (ObservationStatus::Unknown, None)
    );

    // OCR gold 46 -> 70 (a 24 jump) is accepted at once by default, but a lower confirm threshold holds it for a 2nd frame.
    let default_jump = second_gold_frame(Tuning::default(), Some(70));
    assert_eq!(
        (default_jump.status, default_jump.value),
        (ObservationStatus::Observed, Some(70))
    );
    let strict_jump = second_gold_frame(
        Tuning {
            gold_jump_confirm: 10,
            ..Tuning::default()
        },
        Some(70),
    );
    assert_eq!(
        (strict_jump.status, strict_jump.value),
        (ObservationStatus::Stale, Some(46))
    );
}

#[test]
fn temporal_guard_blocks_single_frame_ocr_glitches_and_confirms_sustained_changes() {
    let mut session = MatchSession::new();
    session.active_game_id = Some(42);
    session.last_game_time_secs = 420.0;
    session.last_valid_round = Some(RoundInfo { stage: 3, round: 2 });

    // Live API in mid-game must prevent a 1-frame OCR misread `"1-2"` from resetting match state.
    assert!(!session.detect_new_match(
        true,
        Some(42),
        420.0,
        Some(RoundInfo { stage: 1, round: 2 })
    ));
    // Genuine early-game stage regression or unset game time still triggers new match.
    assert!(session.detect_new_match(true, Some(42), 35.0, Some(RoundInfo { stage: 1, round: 2 })));

    session.next_frame();
    let baseline = session.fuse_observations(&ObservationInputs {
        now_ms: 10_000,
        live_round: None,
        ocr_round: Some(RoundInfo { stage: 3, round: 2 }),
        raw_stage_text: "3-2",
        live_gold: None,
        ocr_gold: Some(46),
        raw_gold_text: "46",
        live_level: None,
        ocr_level: Some(6),
        raw_level_text: "6",
        ocr_xp: None,
        raw_xp_text: "",
        self_hp: None,
        self_hp_source: ObservationSource::None,
    });
    session.last_observations = baseline;

    // Single-frame OCR glitches (`level 6 -> 1`, `round 3-2 -> 8-2`, `gold 46 -> 146`) must stay Stale at old values.
    session.next_frame();
    let glitch = session.fuse_observations(&ObservationInputs {
        now_ms: 10_700,
        live_round: None,
        ocr_round: Some(RoundInfo { stage: 8, round: 2 }),
        raw_stage_text: "8-2",
        live_gold: None,
        ocr_gold: Some(146),
        raw_gold_text: "146",
        live_level: None,
        ocr_level: Some(1),
        raw_level_text: "1",
        ocr_xp: None,
        raw_xp_text: "",
        self_hp: None,
        self_hp_source: ObservationSource::None,
    });
    assert_eq!(glitch.round.value, Some(RoundInfo { stage: 3, round: 2 }));
    assert_eq!(glitch.round.status, ObservationStatus::Stale);
    assert_eq!(glitch.level.value, Some(6));
    assert_eq!(glitch.level.status, ObservationStatus::Stale);
    assert_eq!(glitch.gold.value, Some(46));
    assert_eq!(glitch.gold.status, ObservationStatus::Stale);
    session.last_observations = glitch;

    // Recovery on the next frame accepts normal values cleanly and clears pending glitch state.
    session.next_frame();
    let recovered = session.fuse_observations(&ObservationInputs {
        now_ms: 11_400,
        live_round: None,
        ocr_round: Some(RoundInfo { stage: 3, round: 2 }),
        raw_stage_text: "3-2",
        live_gold: None,
        ocr_gold: Some(46),
        raw_gold_text: "46",
        live_level: None,
        ocr_level: Some(6),
        raw_level_text: "6",
        ocr_xp: None,
        raw_xp_text: "",
        self_hp: None,
        self_hp_source: ObservationSource::None,
    });
    assert_eq!(
        recovered.round.value,
        Some(RoundInfo { stage: 3, round: 2 })
    );
    assert_eq!(recovered.round.status, ObservationStatus::Observed);
    assert_eq!(recovered.level.value, Some(6));
    assert_eq!(recovered.level.status, ObservationStatus::Observed);
    assert_eq!(recovered.gold.value, Some(46));
    assert_eq!(recovered.gold.status, ObservationStatus::Observed);
    session.last_observations = recovered;

    // Sustained 2-frame change (`round 3-2 -> 3-5 -> 3-5`) confirms on frame 2.
    session.next_frame();
    let jump1 = session.fuse_observations(&ObservationInputs {
        now_ms: 12_100,
        live_round: None,
        ocr_round: Some(RoundInfo { stage: 3, round: 5 }),
        raw_stage_text: "3-5",
        live_gold: None,
        ocr_gold: Some(46),
        raw_gold_text: "46",
        live_level: None,
        ocr_level: Some(6),
        raw_level_text: "6",
        ocr_xp: None,
        raw_xp_text: "",
        self_hp: None,
        self_hp_source: ObservationSource::None,
    });
    assert_eq!(jump1.round.value, Some(RoundInfo { stage: 3, round: 2 }));
    assert_eq!(jump1.round.status, ObservationStatus::Stale);
    session.last_observations = jump1;

    session.next_frame();
    let jump2 = session.fuse_observations(&ObservationInputs {
        now_ms: 12_800,
        live_round: None,
        ocr_round: Some(RoundInfo { stage: 3, round: 5 }),
        raw_stage_text: "3-5",
        live_gold: None,
        ocr_gold: Some(46),
        raw_gold_text: "46",
        live_level: None,
        ocr_level: Some(6),
        raw_level_text: "6",
        ocr_xp: None,
        raw_xp_text: "",
        self_hp: None,
        self_hp_source: ObservationSource::None,
    });
    assert_eq!(jump2.round.value, Some(RoundInfo { stage: 3, round: 5 }));
    assert_eq!(jump2.round.status, ObservationStatus::Observed);
}

#[test]
fn phase_scheduler_runs_full_ocr_at_round_start_and_skips_heavy_ocr_in_combat() {
    let r31 = Some(RoundInfo { stage: 3, round: 1 });
    let r32 = Some(RoundInfo { stage: 3, round: 2 });

    // Round transition -> full start-of-phase scan (including shop, traits, inspect, xp, timer).
    let on_round_start = plan_live_ocr_phase(
        r31,
        r32,
        SceneKind::Combat,
        true,
        true,
        false,
        false,
        true,
        4,
        10,
    );
    assert!(on_round_start.full_phase_scan);
    assert!(on_round_start.req.include_traits);
    assert!(on_round_start.req.include_inspect);
    assert!(on_round_start.req.include_shop);
    assert!(on_round_start.req.include_xp);
    assert!(on_round_start.req.include_round_timer);
    assert!(!on_round_start.req.include_gold);

    // Same round during Combat -> keep shop, xp, and bench hover (0ms when cached),
    // while suppressing board hover and skipping heavy traits/inspect/round_timer.
    let combat_bench_hover = plan_live_ocr_phase(
        r32,
        r32,
        SceneKind::Combat,
        true,
        true,
        false,
        true,
        true,
        1,
        10,
    );
    assert!(!combat_bench_hover.full_phase_scan);
    assert!(combat_bench_hover.req.include_shop);
    assert!(combat_bench_hover.req.include_xp);
    assert!(combat_bench_hover.req.include_unit_inspect);
    assert!(!combat_bench_hover.req.include_traits);
    assert!(!combat_bench_hover.req.include_inspect);
    assert!(!combat_bench_hover.req.include_round_timer);

    let combat_board_hover = plan_live_ocr_phase(
        r32,
        r32,
        SceneKind::Combat,
        true,
        true,
        true,
        false,
        true,
        1,
        10,
    );
    assert!(!combat_board_hover.req.include_unit_inspect);

    // Scouting an opponent keeps personal shop/xp HUD live while blocking panel/unit inspect.
    let scouting = plan_live_ocr_phase(
        r32,
        r32,
        SceneKind::ScoutingOpponent,
        true,
        true,
        true,
        true,
        true,
        1,
        10,
    );
    assert!(!scouting.full_phase_scan);
    assert!(scouting.req.include_shop);
    assert!(scouting.req.include_xp);
    assert!(!scouting.req.include_traits);
    assert!(!scouting.req.include_inspect);
    assert!(!scouting.req.include_unit_inspect);

    // Mid-prep (`Planning`, same round, <10 ticks) -> keep shop + xp + hover, skip heavy panels/timer.
    let mid_prep = plan_live_ocr_phase(
        r32,
        r32,
        SceneKind::Planning,
        false,
        false,
        true,
        false,
        true,
        2,
        10,
    );
    assert!(!mid_prep.full_phase_scan);
    assert!(mid_prep.req.include_shop);
    assert!(mid_prep.req.include_xp);
    assert!(mid_prep.req.include_unit_inspect);
    assert!(mid_prep.req.include_gold);
    assert!(!mid_prep.req.include_traits);
    assert!(!mid_prep.req.include_inspect);
    assert!(!mid_prep.req.include_round_timer);

    // Periodic prep refresh after 10 ticks re-enables full scan.
    let refresh = plan_live_ocr_phase(
        r32,
        r32,
        SceneKind::Planning,
        true,
        true,
        false,
        false,
        true,
        10,
        10,
    );
    assert!(refresh.full_phase_scan);
    assert!(refresh.req.include_traits);
    assert!(refresh.req.include_inspect);
    assert!(refresh.req.include_round_timer);
}
