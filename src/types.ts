export type DataSourceMode = "live" | "mock";

export interface RoundInfo {
  stage: number;
  round: number;
}

export interface ShopSlotState {
  slot: number;
  rawText: string;
  matchedChampion: string | null;
  matchedApiName: string | null;
  iconUrl?: string;
  cost: number | null;
  shouldBuy: boolean;
  highlightReason: string | null;
}

export interface AugmentChoiceState {
  slot: number;
  rawText: string;
  matchedAugment: string | null;
  iconUrl?: string;
  tier: string | null;
  rarity: string;
  description: string;
  recommended: boolean;
  reason: string | null;
}

export type HexIdentitySource =
  | "cursor_inspect"
  | "shop_buy_track"
  | "drag_move_track"
  | "trait_solver"
  | "visual_classifier";

export interface SlotIdentity {
  apiName: string;
  name: string;
  iconUrl?: string;
  cost: number;
  source: HexIdentitySource;
  confidence: number;
}

export interface OccupiedSlot {
  index: number;
  stars: number;
  unit?: SlotIdentity | null;
}

export type HexMatchStatus = "exact" | "wrong_unit" | "occupied_unverified" | "empty";

export interface ObservedTrait {
  id: string;
  name: string;
  iconUrl?: string;
  count: number | null;
}

export interface InspectedUnit {
  apiName: string;
  name: string;
  iconUrl?: string;
  cost: number;
}

export interface TargetHexMarker {
  boardIndex: number;
  apiName: string;
  name: string;
  iconUrl?: string;
  cost: number;
  isCarry: boolean;
  occupied: boolean;
  matchStatus?: HexMatchStatus;
  detectedUnitName?: string | null;
}

export interface BoardPositioningAdvice {
  matchedCount: number;
  targetCount: number;
  misplacedIndices: number[];
  markers: TargetHexMarker[];
  summary: string;
}

export interface ObservedItem {
  id: string;
  name: string;
  iconUrl?: string;
  isComponent: boolean;
}

export interface BoardState {
  occupiedHexes: OccupiedSlot[];
  benchSlots: OccupiedSlot[];
  observedTraits: ObservedTrait[];
  inspectedUnit: InspectedUnit | null;
  knownUnits: InspectedUnit[];
  itemBenchCount?: number;
  observedItems?: ObservedItem[];
  positioning: BoardPositioningAdvice | null;
}

export type PlayerIdentitySource =
  | "live_client_api"
  | "lcu_lockfile"
  | "riot_api"
  | "pinned_default";

export interface PlayerIdentity {
  riotId: string;
  gameName: string;
  tagLine: string;
  region: string;
  source: PlayerIdentitySource;
  puuid?: string | null;
  tier?: string | null;
  rank?: string | null;
  leaguePoints?: number | null;
  wins?: number | null;
  losses?: number | null;
  inActiveGame?: boolean | null;
  activeGameId?: number | null;
  apiKeyConfigured: boolean;
  apiAccessMode?: "proxy" | "personal_key" | "none" | string;
  statusMessage?: string | null;
}

export interface LobbyPlayer {
  riotId: string;
  isSelf: boolean;
  isDead: boolean;
  hp?: number | null;
  level?: number | null;
  source: string;
}

export const DEFAULT_PLAYER_IDENTITY: PlayerIdentity = {
  riotId: "tducn#2111",
  gameName: "tducn",
  tagLine: "2111",
  region: "vn2",
  source: "pinned_default",
  puuid: null,
  tier: null,
  rank: null,
  leaguePoints: null,
  wins: null,
  losses: null,
  inActiveGame: null,
  activeGameId: null,
  apiKeyConfigured: false,
  apiAccessMode: "proxy",
  statusMessage: null,
};

export interface LiveGameState {
  source: DataSourceMode;
  connected: boolean;
  liveApiConnected: boolean;
  ocrActive: boolean;
  windowAttached: boolean;
  windowSize: [number, number] | null;
  gameTimeSecs: number;
  round: RoundInfo;
  gold: number | null;
  hp: number | null;
  level: number | null;
  shop: ShopSlotState[];
  augments: AugmentChoiceState[];
  board?: BoardState;
  ocrLatencyMs: number;
  player?: PlayerIdentity;
  lobbyPlayers?: LobbyPlayer[];
}

export type EconomyAction = "save" | "level_up" | "roll" | "stabilize";

export interface EconomyAdvice {
  action: EconomyAction;
  actionLabel: string;
  reason: string;
  tempoNote: string;
  nextInterestThreshold: number;
  goldToInterest: number;
}

export interface RollOdds {
  level: number;
  odds: [number, number, number, number, number];
}

export interface CompSuggestion {
  slug: string;
  title: string;
  tier: string;
  style: string;
  score: number;
  matchedUnits: string[];
  matchedOwnedUnits: string[];
  matchedShopUnits: string[];
  matchedTraits: string[];
}

export interface NormalizedRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface HudCalibration {
  offsetX: number;
  offsetY: number;
  scaleX: number;
  scaleY: number;
  stage: NormalizedRect;
  gold: NormalizedRect;
  level: NormalizedRect;
  shopSlots: [
    NormalizedRect,
    NormalizedRect,
    NormalizedRect,
    NormalizedRect,
    NormalizedRect,
  ];
  augmentSlots: [NormalizedRect, NormalizedRect, NormalizedRect];
  boardHexes?: NormalizedRect[];
  benchSlots?: NormalizedRect[];
  traitPanel?: NormalizedRect;
  inspectPanel?: NormalizedRect;
  itemBenchSlots?: NormalizedRect[];
}

export interface CompUnitItem {
  id: string;
  name: string;
}

export interface CompUnit {
  apiName: string;
  name: string;
  cost: number;
  stars: number;
  boardIndex: number | null;
  items: CompUnitItem[];
}

export interface CompTip {
  stage: string;
  tip: string;
}

export interface CompStats {
  avgPlace: number;
  top4Rate: number;
  winRate: number;
  sampleSize: number;
}

export interface ChampionInfo {
  id: string;
  name: string;
  cost: number;
  iconUrl?: string;
  traits: string[];
  teamCode: string;
  plannerOrder: number | null;
  unlockHint: string;
}

export interface TraitInfo {
  id: string;
  name: string;
  iconUrl?: string;
  breakpoints: number[];
}

export interface AugmentInfo {
  id: string;
  name: string;
  iconUrl?: string;
  description: string;
  tier: string | null;
  rarity: string;
}

export interface MetaComp {
  slug: string;
  title: string;
  tier: string;
  style: string;
  difficulty: string;
  teamPlannerCode: string;
  stats: CompStats | null;
  coreUnits: CompUnit[];
  earlyUnits: CompUnit[];
  augments: string[];
  tips: CompTip[];
}

export interface ItemInfo {
  id: string;
  name: string;
  iconUrl?: string;
  isComponent: boolean;
  recipe: string[];
  recipeNames: string[];
}

export interface OverlaySnapshot {
  state: LiveGameState;
  economy: EconomyAdvice;
  rollOdds: RollOdds | null;
  pinnedComp: MetaComp | null;
  suggestedComps: CompSuggestion[];
  calibration: HudCalibration;
  clickThrough: boolean;
  debugBoxes: boolean;
  boardGuide?: boolean;
}

export interface CatalogSummary {
  patch: string;
  setNumber: number;
  totalChampions: number;
  totalComps: number;
  champions: ChampionInfo[];
  traits: TraitInfo[];
  augments?: AugmentInfo[];
  comps: MetaComp[];
  items: ItemInfo[];
  componentItems: ItemInfo[];
}

export interface OcrDiagnostic {
  windowFound: boolean;
  windowSize: [number, number] | null;
  engineReady: boolean;
  latencyMs: number;
  stageText: string;
  goldText: string;
  levelText: string;
  traitText?: string;
  inspectText?: string;
  boardHexCount?: number;
  benchCount?: number;
  shopTexts: string[];
  augmentTexts: string[];
  message: string;
}

export interface MatchUnitRecord {
  characterId: string;
  tier: number;
  rarity: number;
  itemNames: string[];
}

export interface MatchTraitRecord {
  name: string;
  numUnits: number;
  style: number;
  tierCurrent: number;
  tierTotal: number;
}

export interface MatchParticipantRecord {
  puuid: string;
  riotId: string;
  placement: number;
  level: number;
  goldLeft: number;
  lastRound: number;
  timeEliminated: number;
  totalDamageToPlayers: number;
  playersEliminated: number;
  win: boolean;
  augments: string[];
  traits: MatchTraitRecord[];
  units: MatchUnitRecord[];
}

export interface MatchRecord {
  matchId: string;
  gameDatetime: number;
  gameLengthSecs: number;
  queueId: number;
  tftSetNumber: number;
  tftGameType: string;
  participants: MatchParticipantRecord[];
}

export interface MatchHistoryPayload {
  riotId: string;
  region: string;
  puuid: string | null;
  matches: MatchRecord[];
  lastSyncedMs: number | null;
  statusMessage: string | null;
}

export interface LobbyScoutBoard {
  playerId: string;
  riotId: string;
  units: string[];
  traits: string[];
  lastUpdatedRound: string | null;
  contested?: boolean;
  note?: string;
}
