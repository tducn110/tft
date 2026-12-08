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

export interface OccupiedSlot {
  index: number;
  stars: number;
}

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
}

export interface BoardPositioningAdvice {
  matchedCount: number;
  targetCount: number;
  misplacedIndices: number[];
  markers: TargetHexMarker[];
  summary: string;
}

export interface BoardState {
  occupiedHexes: OccupiedSlot[];
  benchSlots: OccupiedSlot[];
  observedTraits: ObservedTrait[];
  inspectedUnit: InspectedUnit | null;
  knownUnits: InspectedUnit[];
  positioning: BoardPositioningAdvice | null;
}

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
