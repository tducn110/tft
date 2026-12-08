use crate::types::{AugmentChoiceState, DataSourceMode, LiveGameState, RoundInfo, ShopSlotState};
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
                ),
                scenario(
                    495.0,
                    RoundInfo { stage: 3, round: 2 },
                    46,
                    76,
                    6,
                    &["Leona", "Malzahar", "Viego", "Ahri", "Vayne"],
                    &["Túi Đồ Cỡ Đại", "Thợ Rèn Gậy II", "Xứng Đáng Chờ Đợi"],
                ),
                scenario(
                    830.0,
                    RoundInfo { stage: 4, round: 2 },
                    54,
                    58,
                    8,
                    &["Ahri", "Alune", "Yone", "Garen", "Jinx"],
                    &["Mô Hình Đa Cấp Độ", "Thăng Hoa", "Hướng Tới Đỉnh Cao"],
                ),
                scenario(
                    995.0,
                    RoundInfo { stage: 4, round: 5 },
                    34,
                    24,
                    8,
                    &["K'Sante", "Ahri", "Akali", "Taric", "Jax"],
                    &[],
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

fn scenario(
    game_time_secs: f64,
    round: RoundInfo,
    gold: u8,
    hp: u8,
    level: u8,
    shop_names: &[&str; 5],
    augment_names: &[&str],
) -> LiveGameState {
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
        shop: shop_names
            .iter()
            .enumerate()
            .map(|(slot, name)| ShopSlotState {
                slot,
                raw_text: (*name).to_string(),
                matched_champion: Some((*name).to_string()),
                matched_api_name: None,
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
                tier: None,
                rarity: String::new(),
                description: String::new(),
                recommended: false,
                reason: None,
            })
            .collect(),
        ocr_latency_ms: 0,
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
        let s1 = mock.step();
        assert_eq!(s1.round, RoundInfo { stage: 3, round: 2 });
        assert_eq!(s1.shop.len(), 5);
        assert_eq!(s1.augments.len(), 3);
    }
}
