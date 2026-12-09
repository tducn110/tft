use crate::observation::{
    BoardOwner, BoardScanStatus, CoreObservations, FramePerformance, MatchPhase, Observation,
    ObservationSource, SceneKind,
};
use crate::types::{
    AugmentChoiceState, BoardState, DataSourceMode, InspectedUnit, LiveGameState, ObservedTrait,
    OccupiedSlot, PlayerIdentity, RoundInfo, ShopSlotState,
};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Pre-recorded TFT Set 19 match snapshots for offline testing & UI verification
/// without launching a live TFT client (adapted from `tft-synapse/crates/tft-capture/src/mock.rs`).
pub struct MockReader {
    scenarios: Vec<LiveGameState>,
    index: AtomicUsize,
}

impl Default for MockReader {
    fn default() -> Self {
        Self::new()
    }
}

impl MockReader {
    pub fn new() -> Self {
        Self {
            scenarios: vec![
                scenario(
                    320.0,
                    RoundInfo { stage: 2, round: 5 },
                    28,
                    88,
                    5,
                    &["Annie", "Ashe", "K'Sante", "Gnar", "Malzahar"],
                    &[],
                    &[(3, 2), (10, 2), (22, 1), (25, 2), (27, 1)],
                    &[(0, 1), (1, 1)],
                    &[
                        ("DA_Prodigy19", "Phi Thường", 3),
                        ("DA_Bodyguard19", "Vệ Sĩ", 2),
                    ],
                    Some(("DA_Annie19", "Annie", 2)),
                ),
                scenario(
                    495.0,
                    RoundInfo { stage: 3, round: 2 },
                    46,
                    76,
                    6,
                    &["Leona", "Malzahar", "Viego", "Ahri", "Vayne"],
                    &["Túi Đồ Cỡ Đại", "Thợ Rèn Gậy II", "Xứng Đáng Chờ Đợi"],
                    &[(4, 1), (19, 2), (22, 2), (23, 1), (26, 2), (27, 1)],
                    &[(0, 1), (2, 2), (4, 1)],
                    &[("DA_KDA19", "K/DA", 3), ("DA_Prodigy19", "Phi Thường", 3)],
                    Some(("DA_19_Ahri", "Ahri", 4)),
                ),
                scenario(
                    830.0,
                    RoundInfo { stage: 4, round: 2 },
                    54,
                    58,
                    8,
                    &["Ahri", "Alune", "Yone", "Garen", "Jinx"],
                    &["Mô Hình Đa Cấp Độ", "Thăng Hoa", "Hướng Tới Đỉnh Cao"],
                    &[
                        (4, 2),
                        (19, 2),
                        (22, 2),
                        (23, 2),
                        (24, 1),
                        (25, 2),
                        (26, 2),
                        (27, 2),
                    ],
                    &[(0, 2), (1, 1)],
                    &[
                        ("DA_KDA19", "K/DA", 4),
                        ("DA_Prodigy19", "Phi Thường", 4),
                        ("DA_Garen19_UniqueTrait", "Synthwave", 1),
                    ],
                    Some(("DA_Alune19", "Alune", 4)),
                ),
                scenario(
                    995.0,
                    RoundInfo { stage: 4, round: 5 },
                    34,
                    24,
                    8,
                    &["K'Sante", "Ahri", "Akali", "Taric", "Jax"],
                    &[],
                    &[
                        (4, 2),
                        (11, 1),
                        (19, 2),
                        (22, 2),
                        (24, 2),
                        (25, 2),
                        (26, 2),
                        (27, 3),
                    ],
                    &[(0, 2), (3, 1), (5, 1)],
                    &[
                        ("DA_KDA19", "K/DA", 5),
                        ("DA_Choreographer19", "Biên Đạo", 2),
                        ("DA_Garen19_UniqueTrait", "Synthwave", 1),
                    ],
                    Some(("DA_19_Ahri", "Ahri", 4)),
                ),
            ],
            index: AtomicUsize::new(0),
        }
    }

    pub fn current(&self) -> LiveGameState {
        let idx = self.index.load(Ordering::Relaxed) % self.scenarios.len();
        self.scenarios[idx].clone()
    }

    pub fn step(&self) -> LiveGameState {
        let prev = self.index.fetch_add(1, Ordering::Relaxed);
        let next = prev.wrapping_add(1) % self.scenarios.len();
        self.scenarios[next].clone()
    }
}

#[allow(clippy::too_many_arguments)]
fn scenario(
    game_time_secs: f64,
    round: RoundInfo,
    gold: u8,
    hp: u8,
    level: u8,
    shop_names: &[&str; 5],
    augment_names: &[&str],
    hexes: &[(u8, u8)],
    bench: &[(u8, u8)],
    traits: &[(&str, &str, u8)],
    inspected: Option<(&str, &str, u8)>,
) -> LiveGameState {
    let inspected_unit = inspected.map(|(api, name, cost)| InspectedUnit {
        api_name: api.to_string(),
        name: name.to_string(),
        icon_url: String::new(),
        cost,
    });
    let known_units = inspected_unit.clone().into_iter().collect();
    LiveGameState {
        source: DataSourceMode::Mock,
        connected: true,
        live_api_connected: false,
        ocr_active: false,
        window_attached: false,
        window_size: Some((1920, 1080)),
        game_time_secs,
        round,
        gold: Some(gold),
        hp: Some(hp),
        level: Some(level),
        xp_current: Some(12),
        xp_needed: Some(24),
        round_timer_secs: Some(25),
        shop: shop_names
            .iter()
            .enumerate()
            .map(|(slot, name)| ShopSlotState {
                slot,
                raw_text: (*name).to_string(),
                matched_champion: Some((*name).to_string()),
                matched_api_name: None,
                icon_url: String::new(),
                cost: None,
                should_buy: false,
                highlight_reason: None,
            })
            .collect(),
        augments: augment_names
            .iter()
            .enumerate()
            .map(|(slot, name)| AugmentChoiceState {
                slot,
                raw_text: (*name).to_string(),
                matched_augment: Some((*name).to_string()),
                icon_url: String::new(),
                tier: None,
                rarity: String::new(),
                description: String::new(),
                recommended: false,
                reason: None,
            })
            .collect(),
        augment_history: Vec::new(),
        board: BoardState {
            occupied_hexes: hexes
                .iter()
                .map(|&(index, stars)| OccupiedSlot::cv(index, stars))
                .collect(),
            bench_slots: bench
                .iter()
                .map(|&(index, stars)| OccupiedSlot::cv(index, stars))
                .collect(),
            observed_traits: traits
                .iter()
                .map(|&(id, name, count)| ObservedTrait {
                    id: id.to_string(),
                    name: name.to_string(),
                    icon_url: String::new(),
                    count: Some(count),
                })
                .collect(),
            inspected_unit,
            known_units,
            champion_copies: Vec::new(),
            item_bench_count: 0,
            item_bench_occupied_slots: Vec::new(),
            observed_items: Vec::new(),
            positioning: None,
            scan_status: BoardScanStatus::Detected,
            owner: BoardOwner::SelfBoard,
        },
        ocr_latency_ms: 0,
        player: PlayerIdentity::pinned_default(),
        lobby_players: Vec::new(),
        session_id: 1,
        frame_id: 1,
        observed_at_ms: 0,
        match_phase: MatchPhase::InMatch,
        scene: if augment_names.is_empty() {
            SceneKind::Planning
        } else {
            SceneKind::AugmentSelect
        },
        observations: CoreObservations {
            round: Observation::observed(round, ObservationSource::Estimated, None, 0, 1),
            gold: Observation::observed(gold, ObservationSource::Estimated, None, 0, 1),
            hp: Observation::observed(hp, ObservationSource::Estimated, None, 0, 1),
            level: Observation::observed(level, ObservationSource::Estimated, None, 0, 1),
            xp: Observation::observed((12, 24), ObservationSource::Estimated, None, 0, 1),
        },
        performance: FramePerformance::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_reader_cycles_scenarios() {
        let mock = MockReader::new();
        let s0 = mock.current();
        assert_eq!(s0.round, RoundInfo { stage: 2, round: 5 });
        assert_eq!(s0.board.occupied_hexes.len(), 5);
        let s1 = mock.step();
        assert_eq!(s1.round, RoundInfo { stage: 3, round: 2 });
        assert_eq!(s1.shop.len(), 5);
        assert_eq!(s1.augments.len(), 3);
        assert_eq!(s1.board.occupied_hexes.len(), 6);
    }
}
