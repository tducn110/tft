import { DEFAULT_PLAYER_IDENTITY } from "../types";
import type {
  BoardPositioningAdvice, CatalogSummary, ChampionCopySummary, ChampionInfo, CompSuggestion,
  InspectedUnit, LobbyPlayer, MatchPhase, MetaComp, Observation, ObservationStatus,
  ObservedItem, OccupiedSlot, OcrDiagnostic, OverlaySnapshot, PlayerIdentity,
  PlayerIdentitySource, RoundInfo, SceneKind, TraitInfo,
} from "../types";

export { DEFAULT_PLAYER_IDENTITY };

export const PLAYER_SOURCE_LABEL: Record<PlayerIdentitySource, string> = {
  live_client_api: "Live API",
  lcu_lockfile: "LCU",
  riot_api: "Riot API",
  pinned_default: "Ghim",
};

export function resolvePlayerIdentity(snapshot: OverlaySnapshot | null): PlayerIdentity {
  const p = snapshot?.state.player;
  if (!p || !p.riotId?.trim()) return DEFAULT_PLAYER_IDENTITY;
  return p;
}

export function formatPlayerRank(player: PlayerIdentity): string | null {
  if (!player.tier) return null;
  const parts = [player.tier, player.rank].filter(Boolean).join(" ");
  return player.leaguePoints != null ? `${parts} · ${player.leaguePoints} LP` : parts;
}

export type DataStatus = "recognized" | "uncertain" | "missing" | "stale" | "failed" | "manual" | "demo";
export interface DataStatusMeta { label: string; shortLabel: string; description: string; }

export const DATA_STATUS_META: Record<DataStatus, DataStatusMeta> = {
  recognized: { label: "Đã nhận diện", shortLabel: "TRỰC TIẾP", description: "Dữ liệu đọc trực tiếp từ Live API / OCR khớp danh mục." },
  uncertain: { label: "Chưa chắc chắn", shortLabel: "NGHI NGỜ", description: "OCR đọc được ký tự nhưng chưa khớp chắc chắn với danh mục." },
  missing: { label: "Chưa có dữ liệu", shortLabel: "THIẾU", description: "Trường này chưa được đọc hoặc không có trong nguồn hiện tại." },
  stale: { label: "Dữ liệu trễ", shortLabel: "TRỄ", description: "Độ trễ OCR cao hoặc khung hình chưa cập nhật kịp." },
  failed: { label: "Lỗi đọc dữ liệu", shortLabel: "LỖI", description: "Kết nối hoặc bộ đọc OCR gặp lỗi cần kiểm tra lại." },
  manual: { label: "Nhập thủ công", shortLabel: "THỦ CÔNG", description: "Dữ liệu do người chơi tự chỉnh hoặc ghi chú trong phiên." },
  demo: { label: "Dữ liệu Demo", shortLabel: "DEMO", description: "Đang chạy kịch bản giả lập (mock), không phải trận đấu thật." },
};

export const UNKNOWN_DISPLAY = "--";
export const UNKNOWN_LABEL = "Chưa nhận diện";

export interface FieldState<T> { value: T | null; display: string; status: DataStatus; detail?: string; }
export interface CollectionState<T> { items: T[]; status: DataStatus; detail: string; }

export interface NormalizedShopSlot {
  slot: number; rawText: string; championName: string | null; apiName: string | null;
  iconUrl?: string; cost: number | null; traits: string[]; shouldBuy: boolean;
  highlightReason: string | null; status: DataStatus;
}

export interface NormalizedAugmentChoice {
  slot: number; rawText: string; name: string | null; iconUrl?: string; tier: string | null;
  rarity: string; description: string; recommended: boolean; reason: string | null; status: DataStatus;
}

export interface NormalizedTrait {
  id: string; name: string; iconUrl?: string; count: number | null;
  breakpoints: number[]; activeTierIndex: number; nextBreakpoint: number | null; status: DataStatus;
}

export interface NormalizedBoardState {
  status: DataStatus; detail: string; occupiedHexes: OccupiedSlot[]; benchSlots: OccupiedSlot[];
  observedTraits: NormalizedTrait[]; inspectedUnit: InspectedUnit | null;
  knownUnits: InspectedUnit[]; championCopies: ChampionCopySummary[];
  itemBenchCount: number; observedItems: ObservedItem[];
  positioning: BoardPositioningAdvice | null;
}

export interface OpponentScoutingEntry {
  id: string; name: string; hp: number | null; level: number | null;
  traits: string[]; contested: boolean; note?: string; status: DataStatus;
  isSelf?: boolean; isDead?: boolean; lobbySource?: string;
}

export interface NormalizeOptions {
  statusMsg?: string | null;
  diag?: OcrDiagnostic | null;
  stale?: boolean;
  manualOverrides?: { gold?: number; hp?: number; level?: number; stage?: number; round?: number };
  opponentEntries?: OpponentScoutingEntry[];
  seenChampionsInMatch?: string[];
}

export interface NormalizedGameState {
  globalStatus: DataStatus; sourceLabel: string; sourceDetail: string; connected: boolean;
  player: PlayerIdentity; lobbyPlayers: LobbyPlayer[]; seenChampionsInMatch: string[];
  matchPhase: MatchPhase; scene: SceneKind; sessionId: number; frameId: number;
  round: FieldState<RoundInfo>; gold: FieldState<number>; hp: FieldState<number>;
  level: FieldState<number>; xp: FieldState<{ current: number; needed: number }>;
  roundTimerSecs: FieldState<number>; augmentHistory: string[];
  ocrLatencyMs: FieldState<number>;
  shop: CollectionState<NormalizedShopSlot>; augments: CollectionState<NormalizedAugmentChoice>;
  board: NormalizedBoardState; opponents: CollectionState<OpponentScoutingEntry>;
}

function isOpponentEdited(o: OpponentScoutingEntry): boolean {
  return o.status === "manual" || o.contested || o.hp !== null || o.level !== null || o.traits.length > 0 || Boolean(o.note?.trim());
}

/**
 * Merges real Live API / Riot Spectator lobby players (when present) with manual
 * scouting notes (traits, contested, HP, note). When no live lobby data exists,
 * preserves honest manual/missing state without inventing opponent data.
 */
export function resolveOpponentScouting(
  snapshot: OverlaySnapshot | null,
  manualOpponents: OpponentScoutingEntry[] = [],
): CollectionState<OpponentScoutingEntry> {
  const liveLobby = snapshot?.state.lobbyPlayers ?? [];
  if (liveLobby.length > 0) {
    const manualByKey = new Map<string, OpponentScoutingEntry>();
    for (const m of manualOpponents) {
      manualByKey.set(m.id.toLowerCase(), m);
      manualByKey.set(m.name.trim().toLowerCase(), m);
    }
    const merged: OpponentScoutingEntry[] = liveLobby.map((lp) => {
      const key = lp.riotId.trim().toLowerCase();
      const stableId = `lobby-${key}`;
      const matched = manualByKey.get(stableId) ?? manualByKey.get(key);
      const baseStatus: DataStatus = snapshot?.state.source === "mock" ? "demo" : "recognized";
      const hasNotes = matched ? (matched.contested || matched.traits.length > 0 || Boolean(matched.note?.trim()) || matched.hp !== null) : false;
      return {
        id: stableId,
        name: lp.riotId,
        hp: lp.hp ?? matched?.hp ?? null,
        level: lp.level ?? matched?.level ?? null,
        traits: matched?.traits ?? [],
        contested: lp.isSelf ? false : Boolean(matched?.contested),
        note: matched?.note,
        status: hasNotes ? "manual" : baseStatus,
        isSelf: lp.isSelf,
        isDead: lp.isDead,
        lobbySource: lp.source,
      };
    });
    const srcLabel = liveLobby.some((p) => p.source === "live_api")
      ? "Live Client API"
      : liveLobby.some((p) => p.source === "riot_spectator")
        ? "Riot Spectator API"
        : "Overlay OCR cột 8 nhà";
    const hpCount = merged.filter((p) => p.hp !== null).length;
    return {
      items: merged,
      status: snapshot?.state.source === "mock" ? "demo" : "recognized",
      detail: `Đã nhận ${liveLobby.length} người chơi từ ${srcLabel}${hpCount > 0 ? ` (${hpCount} nhà có máu trực tiếp)` : ""} (tộc/hệ & tranh bài vẫn ghi chú thủ công).`,
    };
  }

  const editedCount = manualOpponents.filter(isOpponentEdited).length;
  return editedCount > 0
    ? { items: manualOpponents, status: "manual", detail: `${editedCount} ghi chú soi nhà thủ công.` }
    : { items: manualOpponents, status: "missing", detail: "Chưa nhận danh sách sảnh từ Live API / Riot API — chỉ ghi nhận khi bạn nhập thủ công." };
}

const ERROR_PATTERN = /(lỗi|thất bại|không thể|không khởi động|error|failed)/i;
const STALE_OCR_LATENCY_MS = 2500;

export function isValidRound(round: RoundInfo | null | undefined): boolean {
  return Boolean(round && round.stage >= 1 && round.stage <= 9 && round.round >= 1 && round.round <= 8);
}

export function formatRound(round: RoundInfo | null | undefined): string {
  return isValidRound(round) && round ? `${round.stage}-${round.round}` : UNKNOWN_DISPLAY;
}

/** Formats observed numbers honestly: null/undefined NEVER becomes "0". */
export function formatObservedNumber(value: number | null | undefined, suffix = ""): string {
  return value === null || value === undefined || Number.isNaN(value) ? UNKNOWN_DISPLAY : `${value}${suffix}`;
}

export function resolveGlobalStatus(
  snapshot: OverlaySnapshot | null,
  options?: Pick<NormalizeOptions, "statusMsg" | "diag" | "stale">,
): { status: DataStatus; label: string; detail: string } {
  const msg = options?.statusMsg?.trim() ?? "";
  const hasErrorMsg = msg.length > 0 && ERROR_PATTERN.test(msg);

  if (!snapshot) {
    return hasErrorMsg
      ? { status: "failed", label: "Lỗi khởi tạo", detail: msg }
      : { status: "missing", label: "Đang chờ kết nối", detail: "Chưa nhận được snapshot từ tiến trình nền Tauri." };
  }
  const { state } = snapshot;
  if (state.source === "mock") {
    return { status: "demo", label: `DEMO ${formatRound(state.round)}`, detail: "Dữ liệu mô phỏng cục bộ — không phải trận đấu trực tiếp." };
  }
  if (hasErrorMsg) return { status: "failed", label: "Lỗi nguồn dữ liệu", detail: msg };
  if (options?.diag && !options.diag.engineReady) {
    return { status: "failed", label: "OCR chưa sẵn sàng", detail: options.diag.message || "Bộ đọc OCR chưa khởi tạo xong." };
  }
  if (!state.connected) {
    return {
      status: "missing",
      label: "Chờ trận TFT",
      detail: state.windowAttached
        ? "Đã thấy cửa sổ game nhưng chưa có dữ liệu trận đấu."
        : "Chưa phát hiện cửa sổ hoặc Live Client API của Đấu Trường Chân Lý.",
    };
  }
  if (options?.stale || (state.ocrActive && state.ocrLatencyMs > STALE_OCR_LATENCY_MS)) {
    return { status: "stale", label: state.ocrActive ? `OCR ${state.ocrLatencyMs}ms` : "Dữ liệu trễ", detail: "Chu kỳ cập nhật chậm; hãy đối chiếu lại trực tiếp trong game." };
  }
  if (state.ocrActive) {
    return {
      status: "recognized",
      label: `OCR ${state.ocrLatencyMs}ms`,
      detail: state.liveApiConnected ? "Live Client API và PaddleOCR đang hoạt động." : "PaddleOCR đang đọc trực tiếp từ cửa sổ game.",
    };
  }
  if (state.liveApiConnected) {
    return { status: "recognized", label: "LIVE API", detail: "Live Client API đang kết nối; vùng màn hình cần bật OCR." };
  }
  return { status: "uncertain", label: "Tín hiệu yếu", detail: "Đã gắn phiên nhưng chưa có cả Live API lẫn OCR hoạt động." };
}

function liveFieldStatus(globalStatus: DataStatus): DataStatus {
  if (globalStatus === "demo" || globalStatus === "stale" || globalStatus === "failed") return globalStatus;
  return "recognized";
}

function mapObservationStatus(obsStatus: ObservationStatus, globalStatus: DataStatus): DataStatus {
  if (globalStatus === "demo") return "demo";
  switch (obsStatus) {
    case "observed":
      return globalStatus === "stale" ? "stale" : "recognized";
    case "estimated":
    case "inferred":
      return "uncertain";
    case "stale":
      return "stale";
    case "invalid":
      return "failed";
    case "unknown":
    default:
      return "missing";
  }
}

function normalizeObservedNumber<T extends number>(
  observed: T | null | undefined,
  obs: Observation<T> | undefined,
  override: number | undefined,
  globalStatus: DataStatus,
  suffix = "",
): FieldState<number> {
  if (override !== undefined) {
    return { value: override, display: formatObservedNumber(override, suffix), status: "manual", detail: "Người chơi chỉnh tay." };
  }
  if (obs) {
    const val = obs.value ?? null;
    const status = mapObservationStatus(obs.status, globalStatus);
    if (val === null || val === undefined) {
      return {
        value: null,
        display: UNKNOWN_DISPLAY,
        status: status === "failed" ? "failed" : "missing",
        detail: status === "failed" ? "OCR đọc ký tự không hợp lệ." : UNKNOWN_LABEL,
      };
    }
    return {
      value: val,
      display: formatObservedNumber(val, suffix),
      status,
      detail: obs.source !== "none" ? `Nguồn: ${obs.source}` : undefined,
    };
  }
  if (observed === null || observed === undefined) {
    return { value: null, display: UNKNOWN_DISPLAY, status: "missing", detail: UNKNOWN_LABEL };
  }
  return { value: observed, display: formatObservedNumber(observed, suffix), status: liveFieldStatus(globalStatus) };
}

export function normalizeSnapshot(
  snapshot: OverlaySnapshot | null,
  catalog?: CatalogSummary | null,
  options?: NormalizeOptions,
): NormalizedGameState {
  const global = resolveGlobalStatus(snapshot, options);
  const manual = options?.manualOverrides;
  const player = resolvePlayerIdentity(snapshot);
  const lobbyPlayers = snapshot?.state.lobbyPlayers ?? [];
  const opponents = resolveOpponentScouting(snapshot, options?.opponentEntries ?? []);

  if (!snapshot) {
    const emptyField = <T,>(): FieldState<T> => ({ value: null, display: UNKNOWN_DISPLAY, status: "missing", detail: UNKNOWN_LABEL });
    return {
      globalStatus: global.status, sourceLabel: global.label, sourceDetail: global.detail, connected: false,
      player, lobbyPlayers, seenChampionsInMatch: [...new Set(options?.seenChampionsInMatch ?? [])],
      matchPhase: "idle", scene: "unknown", sessionId: 0, frameId: 0,
      round: emptyField(), gold: emptyField(), hp: emptyField(), level: emptyField(),
      xp: emptyField(), roundTimerSecs: emptyField(), augmentHistory: [], ocrLatencyMs: emptyField(),
      shop: { items: [], status: "missing", detail: "Chưa có dữ liệu Cửa hàng." },
      augments: { items: [], status: "missing", detail: "Chưa có dữ liệu Lõi công nghệ." },
      board: { status: "missing", detail: "Chưa có dữ liệu bàn cờ.", occupiedHexes: [], benchSlots: [], observedTraits: [], inspectedUnit: null, knownUnits: [], championCopies: [], itemBenchCount: 0, observedItems: [], positioning: null },
      opponents,
    };
  }

  const { state } = snapshot;
  const champById = new Map<string, ChampionInfo>();
  const traitById = new Map<string, TraitInfo>();
  const traitByName = new Map<string, TraitInfo>();
  for (const c of catalog?.champions ?? []) champById.set(c.id.toLowerCase(), c);
  for (const t of catalog?.traits ?? []) { traitById.set(t.id.toLowerCase(), t); traitByName.set(t.name, t); }

  const okStatus = liveFieldStatus(global.status);
  const obs = state.observations;
  const manualRound = manual?.stage !== undefined && manual?.round !== undefined ? { stage: manual.stage, round: manual.round } : null;
  const roundVal = obs?.round?.value ?? state.round;
  const round: FieldState<RoundInfo> = manualRound && isValidRound(manualRound)
    ? { value: manualRound, display: formatRound(manualRound), status: "manual" }
    : obs?.round
      ? (isValidRound(roundVal)
          ? { value: roundVal, display: formatRound(roundVal), status: mapObservationStatus(obs.round.status, global.status) }
          : { value: null, display: UNKNOWN_DISPLAY, status: obs.round.status === "invalid" ? "failed" : "missing", detail: obs.round.status === "invalid" ? "OCR đọc vòng đấu không hợp lệ." : UNKNOWN_LABEL })
      : isValidRound(state.round)
        ? { value: state.round, display: formatRound(state.round), status: okStatus }
        : { value: null, display: UNKNOWN_DISPLAY, status: "missing", detail: UNKNOWN_LABEL };

  const gold = normalizeObservedNumber(state.gold, obs?.gold, manual?.gold, global.status);
  const hp = normalizeObservedNumber(state.hp, obs?.hp, manual?.hp, global.status);
  const level = normalizeObservedNumber(state.level, obs?.level, manual?.level, global.status);
  const xpPair = obs?.xp?.value ?? (state.xpCurrent != null && state.xpNeeded != null ? [state.xpCurrent, state.xpNeeded] as [number, number] : null);
  const xp: FieldState<{ current: number; needed: number }> = obs?.xp
    ? (xpPair
        ? { value: { current: xpPair[0], needed: xpPair[1] }, display: `${xpPair[0]}/${xpPair[1]}`, status: mapObservationStatus(obs.xp.status, global.status) }
        : { value: null, display: UNKNOWN_DISPLAY, status: obs.xp.status === "invalid" ? "failed" : "missing", detail: UNKNOWN_LABEL })
    : xpPair
      ? { value: { current: xpPair[0], needed: xpPair[1] }, display: `${xpPair[0]}/${xpPair[1]}`, status: okStatus }
      : { value: null, display: UNKNOWN_DISPLAY, status: "missing", detail: UNKNOWN_LABEL };
  const roundTimerSecs: FieldState<number> = state.roundTimerSecs != null
    ? { value: state.roundTimerSecs, display: `${state.roundTimerSecs}s`, status: okStatus }
    : { value: null, display: UNKNOWN_DISPLAY, status: "missing", detail: UNKNOWN_LABEL };
  const augmentHistory = state.augmentHistory ?? [];
  const ocrLatencyMs: FieldState<number> = state.source === "mock"
    ? { value: 0, display: "0ms", status: "demo" }
    : state.ocrActive
      ? { value: state.ocrLatencyMs, display: `${state.ocrLatencyMs}ms`, status: state.ocrLatencyMs > STALE_OCR_LATENCY_MS ? "stale" : "recognized" }
      : { value: null, display: UNKNOWN_DISPLAY, status: "missing", detail: "OCR chưa bật" };

  const shopSlots: NormalizedShopSlot[] = state.shop.map((slot) => {
    const info = slot.matchedApiName ? champById.get(slot.matchedApiName.toLowerCase()) : undefined;
    const status: DataStatus = slot.matchedChampion ? okStatus : slot.rawText.trim() ? "uncertain" : "missing";
    return {
      slot: slot.slot, rawText: slot.rawText, championName: slot.matchedChampion, apiName: slot.matchedApiName,
      iconUrl: slot.iconUrl || info?.iconUrl, cost: slot.cost ?? info?.cost ?? null, traits: info?.traits ?? [],
      shouldBuy: slot.shouldBuy, highlightReason: slot.highlightReason, status,
    };
  });
  const okShop = shopSlots.filter((s) => s.championName !== null).length;
  const uncShop = shopSlots.filter((s) => s.status === "uncertain").length;
  const shop: CollectionState<NormalizedShopSlot> = !state.connected && state.source === "live"
    ? { items: shopSlots, status: "missing", detail: "Chưa kết nối trận để quét Cửa hàng." }
    : okShop > 0
      ? { items: shopSlots, status: uncShop > 0 && global.status === "recognized" ? "uncertain" : okStatus, detail: `Đã nhận diện ${okShop}/${shopSlots.length} ô cửa hàng.` }
      : uncShop > 0
        ? { items: shopSlots, status: "uncertain", detail: `Đọc được ký tự ở ${uncShop} ô nhưng chưa khớp tên tướng.` }
        : { items: shopSlots, status: "missing", detail: "Chưa nhận diện được tướng nào trong 5 ô Cửa hàng." };

  const augmentItems: NormalizedAugmentChoice[] = state.augments.map((aug) => ({
    slot: aug.slot, rawText: aug.rawText, name: aug.matchedAugment, iconUrl: aug.iconUrl || undefined,
    tier: aug.tier, rarity: aug.rarity, description: aug.description, recommended: aug.recommended,
    reason: aug.reason, status: aug.matchedAugment ? okStatus : aug.rawText.trim() ? "uncertain" : "missing",
  }));
  const augments: CollectionState<NormalizedAugmentChoice> = augmentItems.length === 0
    ? { items: [], status: "missing", detail: "Không phát hiện bảng chọn 3 Lõi đang mở." }
    : { items: augmentItems, status: augmentItems.every((a) => a.name !== null) ? okStatus : "uncertain", detail: `Đang theo dõi ${augmentItems.length} lựa chọn Lõi.` };

  const rawBoard = state.board;
  const observedTraits: NormalizedTrait[] = (rawBoard?.observedTraits ?? []).map((tr) => {
    const info = traitById.get(tr.id.toLowerCase()) ?? traitByName.get(tr.name);
    const breakpoints = info?.breakpoints ?? [];
    const activeTierIndex = tr.count !== null ? breakpoints.reduce((acc, bp, idx) => (tr.count! >= bp ? idx : acc), -1) : -1;
    const nextBreakpoint = tr.count !== null ? (breakpoints.find((bp) => bp > tr.count!) ?? null) : (breakpoints[0] ?? null);
    return { id: tr.id, name: tr.name, iconUrl: tr.iconUrl || info?.iconUrl, count: tr.count, breakpoints, activeTierIndex, nextBreakpoint, status: tr.count === null ? "uncertain" : okStatus };
  });
  const itemBenchCount = rawBoard?.itemBenchCount ?? 0;
  const observedItems = rawBoard?.observedItems ?? [];
  const hasBoardSignals = Boolean(
    rawBoard && (rawBoard.occupiedHexes.length || rawBoard.benchSlots.length || observedTraits.length || rawBoard.inspectedUnit || rawBoard.knownUnits.length || itemBenchCount > 0 || observedItems.length || rawBoard.positioning),
  );
  const scanStatus = rawBoard?.scanStatus;
  const hasUncertainBoard = Boolean(
    rawBoard && ((rawBoard.occupiedHexes.length > 0 && rawBoard.knownUnits.length === 0) || observedTraits.some((tr) => tr.count === null) || scanStatus === "occluded" || scanStatus === "viewing_opponent"),
  );
  const boardStatus: DataStatus =
    scanStatus === "invalid_layout"
      ? "failed"
      : scanStatus === "occluded"
        ? "stale"
        : okStatus === "recognized" && hasUncertainBoard
          ? "uncertain"
          : okStatus;
  const boardSuffix =
    scanStatus === "viewing_opponent"
      ? " · Đang soi nhà đối thủ (giữ nguyên bàn mình)"
      : scanStatus === "occluded"
        ? " · Khung hình bị che/chuyển cảnh"
        : "";
  const board: NormalizedBoardState = !rawBoard || !hasBoardSignals
    ? {
        status: scanStatus === "invalid_layout" ? "failed" : "missing",
        detail: !rawBoard ? "Snapshot hiện tại không chứa dữ liệu bàn cờ." : "Chưa phát hiện đơn vị hoặc tộc/hệ nào trên sân từ CV/OCR.",
        occupiedHexes: [], benchSlots: [], observedTraits: [], inspectedUnit: null, knownUnits: [], championCopies: [], itemBenchCount: 0, observedItems: [], positioning: null,
      }
    : {
        status: boardStatus,
        detail: `${rawBoard.occupiedHexes.length} ô sân · ${rawBoard.benchSlots.length} ô chờ · ${observedTraits.length} tộc/hệ${itemBenchCount > 0 ? ` · ${itemBenchCount} ô khay đồ` : ""}${boardSuffix}`,
        occupiedHexes: rawBoard.occupiedHexes, benchSlots: rawBoard.benchSlots, observedTraits,
        inspectedUnit: rawBoard.inspectedUnit, knownUnits: rawBoard.knownUnits,
        championCopies: rawBoard.championCopies ?? [],
        itemBenchCount, observedItems, positioning: rawBoard.positioning,
      };

  const seenSet = new Set<string>(options?.seenChampionsInMatch ?? []);
  for (const u of rawBoard?.knownUnits ?? []) seenSet.add(u.apiName);
  if (rawBoard?.inspectedUnit) seenSet.add(rawBoard.inspectedUnit.apiName);
  for (const s of shopSlots) {
    if (s.apiName) seenSet.add(s.apiName);
  }
  const seenChampionsInMatch = [...seenSet];

  return {
    globalStatus: global.status, sourceLabel: global.label, sourceDetail: global.detail, connected: state.connected,
    player, lobbyPlayers, seenChampionsInMatch,
    matchPhase: state.matchPhase ?? (state.connected ? "in_match" : "idle"),
    scene: state.scene ?? "unknown",
    sessionId: state.sessionId ?? 0,
    frameId: state.frameId ?? 0,
    round, gold, hp, level, xp, roundTimerSecs, augmentHistory, ocrLatencyMs, shop, augments, board, opponents,
  };
}

/* ==========================================================================
   Decision Support Derivation (Strictly Observed Facts — Zero Fabrication)
   ========================================================================== */

export type DecisionAction = "Roll" | "Level up" | "Save gold" | "Stabilize" | "Pivot" | "Contest";
export type DecisionPriority = "high" | "medium" | "low";
export interface DecisionSupportingItem { label: string; value: string; status: DataStatus; }
export interface DecisionRecommendation {
  id: string; action: DecisionAction; priority: DecisionPriority; title: string; reasoning: string;
  supportingData: DecisionSupportingItem[]; changeConditions: string[]; status: DataStatus; confidenceNote: string;
}
export interface CustomDecisionNotes {
  contestedUnits?: string[]; contestedComps?: string[]; opponentEntries?: OpponentScoutingEntry[];
  seenChampionsInMatch?: string[]; bagComponents?: string[];
  craftableItems?: { id: string; name: string; isBis: boolean }[]; note?: string;
}

const ECON_ACTION_MAP: Record<OverlaySnapshot["economy"]["action"], DecisionAction> = {
  stabilize: "Stabilize", level_up: "Level up", roll: "Roll", save: "Save gold",
};

function describeCompMatch(s: CompSuggestion): string {
  const parts = [
    s.matchedTraits.length ? `Tộc/hệ: ${s.matchedTraits.join(", ")}` : "",
    s.matchedOwnedUnits.length ? `Đang có: ${s.matchedOwnedUnits.join(", ")}` : "",
    s.matchedShopUnits.length ? `Cửa hàng: ${s.matchedShopUnits.join(", ")}` : "",
  ].filter(Boolean);
  return parts.join(" · ") || `Khớp ${s.matchedUnits.join(", ")}`;
}

export function deriveDecisionRecommendations(
  snapshot: OverlaySnapshot | null,
  pinnedComp: MetaComp | null,
  customNotes?: CustomDecisionNotes,
  options?: NormalizeOptions,
): DecisionRecommendation[] {
  const n = normalizeSnapshot(snapshot, null, options);
  if (!snapshot || !snapshot.state.connected) {
    return [{
      id: "waiting-for-match", action: "Save gold", priority: "low",
      title: "Chưa đủ dữ liệu trực tiếp để khuyến nghị",
      reasoning: "Hệ thống chưa đọc được Vàng, Cấp và Vòng đấu từ trận TFT hiện tại nên tạm không đưa ra hành động kinh tế.",
      supportingData: [
        { label: "Vòng", value: n.round.display, status: n.round.status },
        { label: "Cấp", value: n.level.display, status: n.level.status },
        { label: "Vàng", value: n.gold.display, status: n.gold.status },
        { label: "Máu", value: n.hp.display, status: n.hp.status },
      ],
      changeConditions: [
        `Vào trận Đấu Trường Chân Lý để Live Client API và OCR tự động đọc dữ liệu cho ${n.player.riotId}.`,
        "Hoặc mở mục tài khoản ở thanh trên cùng để đồng bộ Riot API (hạng & trạng thái trận).",
      ],
      status: n.globalStatus,
      confidenceNote: "Chưa có quan sát thực tế; không tự nội suy chỉ số thay thế.",
    }];
  }

  const { state, economy, rollOdds, suggestedComps } = snapshot;
  const activePinned = pinnedComp ?? snapshot.pinnedComp;
  const baseStatus = n.globalStatus;
  const out: DecisionRecommendation[] = [];

  const hasCoreEcon = n.gold.value !== null && n.level.value !== null && n.round.value !== null;
  const econAction = ECON_ACTION_MAP[economy.action] ?? "Save gold";
  const econPriority: DecisionPriority = econAction === "Stabilize" ? "high" : econAction === "Level up" || econAction === "Roll" ? "medium" : "low";
  const econData: DecisionSupportingItem[] = [
    { label: "Vòng", value: n.round.display, status: n.round.status },
    { label: "Cấp", value: n.level.display, status: n.level.status },
    { label: "Vàng", value: n.gold.display, status: n.gold.status },
    { label: "Máu", value: n.hp.display, status: n.hp.status },
  ];
  if (n.xp.value) econData.push({ label: "XP", value: n.xp.display, status: n.xp.status });
  if (economy.nextInterestThreshold > 0) {
    econData.push({
      label: "Mốc lợi tức",
      value: economy.goldToInterest > 0 ? `${economy.nextInterestThreshold}g (thiếu ${economy.goldToInterest}g)` : `${economy.nextInterestThreshold}g (tối đa)`,
      status: hasCoreEcon ? baseStatus : "missing",
    });
  }
  if (rollOdds) {
    econData.push({ label: `Tỷ lệ Cấp ${rollOdds.level}`, value: `3v:${rollOdds.odds[2]}% · 4v:${rollOdds.odds[3]}% · 5v:${rollOdds.odds[4]}%`, status: baseStatus });
  }
  const econConds: string[] = econAction === "Save gold"
    ? ["Chuyển sang Roll ổn định ngay nếu máu <= 28 HP.", "Chuyển sang Lên cấp khi vàng vượt mốc 50g và tới nhịp vòng 3-2 / 4-1."]
    : econAction === "Level up"
      ? ["Dừng mua XP nếu cần giữ tối thiểu 50g hoặc cần mua tướng chủ lực ngay.", "Chuyển sang Roll ổn định nếu máu <= 28 HP."]
      : econAction === "Roll"
        ? ["Ngừng roll khi đã nâng đủ khung chủ lực 2 sao hoặc vàng chạm ngưỡng 50g."]
        : ["Khi bàn đã đủ khung 2 sao và giữ được máu, quay lại tích lợi tức."];
  if (economy.tempoNote) econConds.push(`Nhịp vòng: ${economy.tempoNote}`);

  out.push({
    id: `economy-${economy.action}`, action: econAction, priority: econPriority,
    title: economy.actionLabel || "Theo dõi kinh tế", reasoning: economy.reason,
    supportingData: econData, changeConditions: econConds, status: hasCoreEcon ? baseStatus : "missing",
    confidenceNote: !hasCoreEcon
      ? "Thiếu chỉ số Vàng/Cấp/Vòng từ OCR; hãy xác nhận trực tiếp trên màn hình."
      : baseStatus === "demo"
        ? "Tính trên dữ liệu kịch bản Demo."
        : `Tính trực tiếp từ Vàng, Cấp, Máu và nhịp vòng quan sát được${n.xp.value ? ", kèm XP hiện có" : " (chưa đọc được XP)"}.`,
  });

  const buySlots = n.shop.items.filter((s) => s.shouldBuy && s.championName);
  if (buySlots.length > 0) {
    out.push({
      id: "shop-buy-matches", action: "Roll", priority: "high",
      title: `Mua ngay ${buySlots.map((s) => s.championName).join(", ")} trong Cửa hàng`,
      reasoning: activePinned ? `Phát hiện ${buySlots.length} tướng khớp bài đang ghim (${activePinned.title}).` : `Phát hiện ${buySlots.length} ô cửa hàng nên mua.`,
      supportingData: buySlots.map((s) => ({
        label: `Ô ${s.slot + 1}`,
        value: `${s.championName}${s.cost ? ` (${s.cost}v)` : ""}${s.highlightReason ? ` · ${s.highlightReason}` : ""}`,
        status: s.status,
      })),
      changeConditions: ["Bỏ qua nếu việc mua làm gãy mốc lợi tức quan trọng mà chưa có đôi.", "Xác nhận lại tên tướng nếu OCR đang báo trễ hoặc nghi ngờ."],
      status: n.shop.status,
      confidenceNote: n.shop.status === "uncertain" ? "Một số ô khác trong cửa hàng chưa khớp chắc chắn tên tướng." : "Khớp trực tiếp tên tướng OCR với danh sách tướng của bài đang ghim.",
    });
  }

  const pos = state.board?.positioning;
  const markers = pos?.markers ?? [];
  const wrongMarkers = markers.filter((m) => m.matchStatus === "wrong_unit");
  const exactCount = markers.filter((m) => m.matchStatus === "exact").length;
  if (pos && (wrongMarkers.length > 0 || pos.matchedCount < pos.targetCount || pos.misplacedIndices.length > 0)) {
    const positioningPriority: DecisionPriority = wrongMarkers.length > 0 ? "high" : pos.misplacedIndices.length > 0 ? "medium" : "low";
    const supportingPos: DecisionSupportingItem[] = [
      { label: "Khớp vị trí", value: `${pos.matchedCount}/${pos.targetCount} ô mục tiêu`, status: wrongMarkers.length > 0 ? "uncertain" : n.board.status },
      { label: "Số tướng trên sân", value: `${state.board?.occupiedHexes.length ?? 0} ô có đơn vị`, status: n.board.status },
    ];
    if (exactCount > 0 || wrongMarkers.length > 0) {
      supportingPos.push({ label: "Xác minh tên tướng", value: `${exactCount} đúng · ${wrongMarkers.length} sai ô`, status: wrongMarkers.length > 0 ? "uncertain" : n.board.status });
    }
    out.push({
      id: "board-positioning", action: "Stabilize", priority: positioningPriority,
      title: wrongMarkers.length > 0 ? `Đặt sai tướng tại ${wrongMarkers.length} ô mục tiêu` : "Điều chỉnh vị trí đội hình trên sân",
      reasoning: pos.summary,
      supportingData: supportingPos,
      changeConditions: ["Đổi góc xếp chủ lực khi bạn tự soi thấy đối thủ đặt khống chế hoặc sát thủ cùng phía."],
      status: n.board.status,
      confidenceNote: exactCount > 0 || wrongMarkers.length > 0
        ? "Kết hợp CV thanh máu và định danh đa tín hiệu (mua Shop, kéo ô, soi tướng, tộc/hệ)."
        : "CV chỉ phát hiện ô có đơn vị và cấp sao, chưa đọc chính xác tên từng tướng trên mỗi ô nếu không soi.",
    });
  }

  const craftable = customNotes?.craftableItems ?? [];
  const obsItems = n.board.observedItems;
  if (craftable.length > 0 || obsItems.length > 0 || n.board.itemBenchCount > 0) {
    const bisCraft = craftable.filter((it) => it.isBis);
    const hasManualBag = (customNotes?.bagComponents?.length ?? 0) > 0;
    const itemStatus: DataStatus = obsItems.length > 0 || n.board.itemBenchCount > 0
      ? (hasManualBag ? "manual" : n.board.status)
      : "manual";
    const supporting: DecisionSupportingItem[] = [];
    if (n.board.itemBenchCount > 0) {
      supporting.push({ label: "Khay trang bị (CV)", value: `${n.board.itemBenchCount}/10 ô có mảnh đồ`, status: n.board.status });
    }
    if (obsItems.length > 0) {
      supporting.push({ label: "Đồ soi qua OCR", value: obsItems.slice(0, 4).map((i) => i.name).join(", "), status: n.board.status });
    }
    if (bisCraft.length > 0) {
      supporting.push({ label: "Ghép chuẩn bài ghim", value: bisCraft.slice(0, 3).map((i) => i.name).join(", "), status: "manual" });
    } else if (craftable.length > 0) {
      supporting.push({ label: "Có thể ghép ngay", value: craftable.slice(0, 3).map((i) => i.name).join(", "), status: "manual" });
    }
    out.push({
      id: "item-craft-guide",
      action: "Stabilize",
      priority: bisCraft.length > 0 ? "high" : "medium",
      title: bisCraft.length > 0
        ? `Ghép ngay đồ chuẩn: ${bisCraft[0].name}`
        : craftable.length > 0
          ? `Có ${craftable.length} món có thể ghép giữ máu`
          : `Phát hiện ${n.board.itemBenchCount || obsItems.length} trang bị trên overlay`,
      reasoning: bisCraft.length > 0
        ? `Túi mảnh đồ hiện tại ghép được ${bisCraft.length} trang bị chuẩn cho bài đang ghim (${activePinned?.title ?? "bài ghim"}).`
        : obsItems.length > 0
          ? `OCR đã ghi nhận ${obsItems.length} trang bị khi soi; hãy đối chiếu với chủ lực bài ghim để ghép giữ máu.`
          : `CV phát hiện ${n.board.itemBenchCount} ô có trang bị ở khay đồ bên trái; chọn mảnh ở mục 02 — Thống kê > Trang bị để xem công thức ghép.`,
      supportingData: supporting,
      changeConditions: [
        "Giữ mảnh nếu sắp tới vòng đi chợ hoặc chỉ còn thiếu 1 mảnh cho đồ chuẩn chủ lực.",
        "Ưu tiên ghép đồ phòng thủ cho tuyến trước khi đang bị mất nhiều máu.",
      ],
      status: itemStatus,
      confidenceNote: obsItems.length > 0
        ? "Kết hợp nhận diện OCR từ khung soi và túi mảnh đồ thủ công (chưa nhận diện tự động từng icon trên khay khi chưa soi)."
        : hasManualBag
          ? "Tính từ danh sách mảnh đồ bạn chọn trong túi đồ; chưa tự nhận diện icon mảnh đồ trên khay."
          : "CV mới đếm số ô có mảnh đồ trên khay bên trái; cần soi hoặc nhập mảnh để gợi ý công thức.",
    });
  }

  const topPivot = suggestedComps.find((c) => !activePinned || c.slug !== activePinned.slug);
  if (topPivot && (!activePinned || topPivot.matchedOwnedUnits.length >= 2 || topPivot.matchedTraits.length >= 2)) {
    out.push({
      id: `pivot-${topPivot.slug}`, action: "Pivot", priority: !activePinned ? "medium" : "low",
      title: activePinned ? `Cân nhắc xoay sang ${topPivot.title} (Hạng ${topPivot.tier})` : `Định hướng khung ${topPivot.title} (Hạng ${topPivot.tier})`,
      reasoning: describeCompMatch(topPivot),
      supportingData: [
        { label: "Lối chơi", value: topPivot.style, status: baseStatus },
        { label: "Tướng đã có", value: topPivot.matchedOwnedUnits.join(", ") || UNKNOWN_DISPLAY, status: topPivot.matchedOwnedUnits.length ? baseStatus : "missing" },
        { label: "Tộc/hệ khớp", value: topPivot.matchedTraits.join(", ") || UNKNOWN_DISPLAY, status: topPivot.matchedTraits.length ? baseStatus : "missing" },
        { label: "Trong cửa hàng", value: topPivot.matchedShopUnits.join(", ") || UNKNOWN_DISPLAY, status: topPivot.matchedShopUnits.length ? baseStatus : "missing" },
      ],
      changeConditions: ["Chỉ xoay bài khi mảnh trang bị hiện có phù hợp với chủ lực mục tiêu (hệ thống không tự đọc túi đồ).", "Giữ bài cũ nếu đã chốt lõi đặc thù hoặc có chủ lực 2 sao."],
      status: baseStatus,
      confidenceNote: "Gợi ý dựa trên tướng/tộc/hệ/lõi quan sát được — không sử dụng tỷ lệ thắng hay sức mạnh giao tranh.",
    });
  }

  const contestedOpps = (customNotes?.opponentEntries ?? []).filter((o) => o.contested);
  const contestedUnits = customNotes?.contestedUnits ?? [];
  const contestedComps = customNotes?.contestedComps ?? [];
  if (contestedOpps.length || contestedUnits.length || contestedComps.length) {
    const supporting: DecisionSupportingItem[] = [];
    if (contestedOpps.length) supporting.push({ label: "Đối thủ trùng bài", value: contestedOpps.map((o) => o.name).join(", "), status: "manual" });
    if (contestedUnits.length) supporting.push({ label: "Tướng bị tranh", value: contestedUnits.join(", "), status: "manual" });
    if (contestedComps.length) supporting.push({ label: "Bài bị tranh", value: contestedComps.join(", "), status: "manual" });
    out.push({
      id: "contest-manual", action: "Contest", priority: contestedOpps.length >= 2 ? "high" : "medium",
      title: contestedOpps.length >= 2 ? "Trùng bài nặng — cân nhắc né hoặc roll sớm" : "Có nhà trùng bài theo ghi chú soi nhà",
      reasoning: customNotes?.note?.trim() || "Dựa trên ghi chú soi nhà bạn đã nhập, bài hiện tại có đối thủ chơi chung khung tướng.",
      supportingData: supporting,
      changeConditions: ["Bỏ đánh dấu trong mục Soi nhà nếu đối thủ xoay bài hoặc bị loại.", "Ưu tiên xoay bài phụ dùng chung đồ nếu bị tranh 2 nhà trở lên."],
      status: "manual",
      confidenceNote: "Dựa 100% trên ghi chú soi nhà thủ công của bạn, không do OCR tự quét.",
    });
  } else {
    out.push({
      id: "contest-unavailable", action: "Contest", priority: "low",
      title: "Chưa có dữ liệu tranh bài từ 7 đối thủ",
      reasoning: "OCR/CV hiện tại chỉ đọc bàn cờ và cửa hàng của bạn, không tự động quét sân đối thủ để đếm số nhà trùng bài.",
      supportingData: [{ label: "Dữ liệu soi nhà", value: UNKNOWN_DISPLAY, status: "missing" }],
      changeConditions: ["Mở 02 — Thống kê > Soi nhà để tự đánh dấu đối thủ trùng bài khi cần cảnh báo."],
      status: "missing",
      confidenceNote: "Hệ thống không bịa số lượng nhà tranh bài khi chưa có dữ liệu soi nhà.",
    });
  }

  return out;
}
