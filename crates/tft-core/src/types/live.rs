use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataSourceMode {
    Live,
    Mock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RoundInfo {
    pub stage: u8,
    pub round: u8,
}

impl RoundInfo {
    pub fn is_valid(&self) -> bool {
        (1..=9).contains(&self.stage) && (1..=8).contains(&self.round)
    }

    pub fn label(&self) -> String {
        if !self.is_valid() {
            "--".to_string()
        } else {
            format!("{}-{}", self.stage, self.round)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopSlotState {
    pub slot: usize,
    pub raw_text: String,
    pub matched_champion: Option<String>,
    pub matched_api_name: Option<String>,
    #[serde(default)]
    pub icon_url: String,
    pub cost: Option<u8>,
    pub should_buy: bool,
    pub highlight_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentChoiceState {
    pub slot: usize,
    pub raw_text: String,
    pub matched_augment: Option<String>,
    #[serde(default)]
    pub icon_url: String,
    pub tier: Option<String>,
    pub rarity: String,
    pub description: String,
    pub recommended: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveGameState {
    pub source: DataSourceMode,
    pub connected: bool,
    pub live_api_connected: bool,
    pub ocr_active: bool,
    pub window_attached: bool,
    pub window_size: Option<(u32, u32)>,
    pub game_time_secs: f64,
    pub round: RoundInfo,
    pub gold: Option<u8>,
    pub hp: Option<u8>,
    pub level: Option<u8>,
    #[serde(default)]
    pub xp_current: Option<u8>,
    #[serde(default)]
    pub xp_needed: Option<u8>,
    #[serde(default)]
    pub round_timer_secs: Option<u8>,
    pub shop: Vec<ShopSlotState>,
    #[serde(default)]
    pub augments: Vec<AugmentChoiceState>,
    #[serde(default)]
    pub augment_history: Vec<String>,
    #[serde(default)]
    pub board: BoardState,
    pub ocr_latency_ms: u64,
    #[serde(default)]
    pub player: PlayerIdentity,
    #[serde(default)]
    pub lobby_players: Vec<LobbyPlayer>,
    #[serde(default)]
    pub session_id: u64,
    #[serde(default)]
    pub frame_id: u64,
    #[serde(default)]
    pub observed_at_ms: u64,
    #[serde(default)]
    pub match_phase: MatchPhase,
    #[serde(default)]
    pub scene: SceneKind,
    #[serde(default)]
    pub observations: CoreObservations,
    #[serde(default)]
    pub performance: FramePerformance,
}

impl LiveGameState {
    pub fn disconnected() -> Self {
        Self {
            source: DataSourceMode::Live,
            connected: false,
            live_api_connected: false,
            ocr_active: false,
            window_attached: false,
            window_size: None,
            game_time_secs: 0.0,
            round: RoundInfo::default(),
            gold: None,
            hp: None,
            level: None,
            xp_current: None,
            xp_needed: None,
            round_timer_secs: None,
            shop: (0..5)
                .map(|slot| ShopSlotState {
                    slot,
                    raw_text: String::new(),
                    matched_champion: None,
                    matched_api_name: None,
                    icon_url: String::new(),
                    cost: None,
                    should_buy: false,
                    highlight_reason: None,
                })
                .collect(),
            augments: Vec::new(),
            augment_history: Vec::new(),
            board: BoardState::default(),
            ocr_latency_ms: 0,
            player: PlayerIdentity::pinned_default(),
            lobby_players: Vec::new(),
            session_id: 0,
            frame_id: 0,
            observed_at_ms: 0,
            match_phase: MatchPhase::Idle,
            scene: SceneKind::Unknown,
            observations: CoreObservations::default(),
            performance: FramePerformance::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlaySnapshot {
    pub state: LiveGameState,
    pub economy: EconomyAdvice,
    pub roll_odds: Option<RollOdds>,
    pub pinned_comp: Option<MetaComp>,
    #[serde(default)]
    pub suggested_comps: Vec<CompSuggestion>,
    pub calibration: HudCalibration,
    pub click_through: bool,
    pub debug_boxes: bool,
    #[serde(default)]
    pub board_guide: bool,
    #[serde(default)]
    pub resolved_layout: Option<crate::calibration::ResolvedLayout>,
}
