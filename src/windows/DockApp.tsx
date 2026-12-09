import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  BarChart3, BookOpen, Compass, GitCompare, Grid, History, LayoutGrid, RefreshCw, Repeat, Sparkles, Swords,
} from "lucide-react";
import BoardBuilder from "../BoardBuilder";
import PivotFinder from "../PivotFinder";
import { costTileClass } from "../components/ui/AssetIcon";
import { DataStatusBadge, ErrorState } from "../components/ui/ControlPrimitives";
import {
  buildAugmentByName, buildChampionByApi, buildItemById, buildTraitByName, canCraftFromBag, filterMetaComps,
} from "../features/comps/catalogSelectors";
import CompareComps from "../features/comps/CompareComps";
import CompsTab, { formatViStyle, type StyleFilter, type TierFilter } from "../features/comps/CompsTab";
import ReferenceTab from "../features/comps/ReferenceTab";
import LiveHudStrip, { LiveTelemetryPanel, type AppContext } from "../features/hud/LiveHudStrip";
import ItemsTab from "../features/items/ItemsTab";
import BoardWorkspace from "../features/live/BoardWorkspace";
import DecisionWorkspace from "../features/live/DecisionWorkspace";
import MatchHistoryPanel, { matchRecordToLobbyBoards } from "../features/live/MatchHistoryPanel";
import StatisticsWorkspace, { type StatsSubTab } from "../features/live/StatisticsWorkspace";
import { formatRound, normalizeSnapshot, type OpponentScoutingEntry } from "../lib/dataState";
import type { CatalogSummary, LobbyScoutBoard, MatchHistoryPayload, MatchRecord, MetaComp, OverlaySnapshot } from "../types";

type LiveWorkspaceId = "board" | "stats" | "decision" | "history";
type LibraryTabId = "comps" | "compare" | "pivot" | "board" | "items" | "reference";

const FAVORITES_KEY = "tft_overlay_favorite_comps_v1";
const OPPONENTS_KEY = "tft_overlay_opponents_v1";
const LOBBY_BOARDS_KEY = "tft_overlay_lobby_boards_v1";
const isTauriRuntime = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const readJson = (key: string, fallback: unknown): unknown => { try { return JSON.parse(localStorage.getItem(key) ?? "null") ?? fallback; } catch { return fallback; } };
const defaultOpponents = (): OpponentScoutingEntry[] =>
  Array.from({ length: 7 }, (_, i) => ({ id: `opp-${i + 1}`, name: `Đối thủ ${i + 1}`, hp: null, level: null, traits: [], contested: false, note: "", status: "missing" }));

function loadOpponents(): OpponentScoutingEntry[] {
  const raw = readJson(OPPONENTS_KEY, null);
  if (!Array.isArray(raw) || raw.length === 0) return defaultOpponents();
  return raw.map((item, idx) => ({
    id: typeof item?.id === "string" ? item.id : `opp-${idx + 1}`,
    name: typeof item?.name === "string" && item.name.trim() ? item.name : `Đối thủ ${idx + 1}`,
    hp: typeof item?.hp === "number" ? item.hp : null, level: typeof item?.level === "number" ? item.level : null,
    traits: Array.isArray(item?.traits) ? item.traits.filter((t: unknown) => typeof t === "string") : [],
    contested: Boolean(item?.contested), note: typeof item?.note === "string" ? item.note : "",
    status: item?.status === "manual" || item?.contested ? "manual" : "missing",
  }));
}

function loadLobbyBoards(): LobbyScoutBoard[] {
  const raw = readJson(LOBBY_BOARDS_KEY, []);
  return Array.isArray(raw) ? raw.filter((b): b is LobbyScoutBoard => Boolean(b && typeof b.playerId === "string" && typeof b.riotId === "string" && Array.isArray(b.units) && Array.isArray(b.traits))) : [];
}

const loadFavorites = (): Set<string> => { const arr = readJson(FAVORITES_KEY, []); return Array.isArray(arr) ? new Set(arr) : new Set(); };

const LIVE_WORKSPACES: { id: LiveWorkspaceId; num: string; label: string; icon: typeof LayoutGrid }[] = [
  { id: "board", num: "01", label: "BOARD", icon: LayoutGrid },
  { id: "stats", num: "02", label: "STATISTICS", icon: BarChart3 },
  { id: "decision", num: "03", label: "DECISION SUPPORT", icon: Compass },
  { id: "history", num: "04", label: "LỊCH SỬ ĐẤU", icon: History },
];

const LIBRARY_TABS: { id: LibraryTabId; label: string; icon: typeof Swords }[] = [
  { id: "comps", label: "Đội hình", icon: Swords }, { id: "compare", label: "So sánh", icon: GitCompare },
  { id: "pivot", label: "Xoay bài", icon: Repeat }, { id: "board", label: "Dựng bàn", icon: Grid },
  { id: "items", label: "Ghép đồ", icon: Sparkles }, { id: "reference", label: "Tra cứu", icon: BookOpen },
];

function cycleTab<T>(e: KeyboardEvent<HTMLButtonElement>, list: { id: T }[], idx: number, onSelect: (id: T) => void) {
  if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
  e.preventDefault();
  onSelect(list[(idx + (e.key === "ArrowRight" ? 1 : -1) + list.length) % list.length].id);
}

export default function DockApp() {
  // All React hooks stay unconditional before any early return (hook-order invariant).
  const [snapshot, setSnapshot] = useState<OverlaySnapshot | null>(null);
  const [catalog, setCatalog] = useState<CatalogSummary | null>(null);
  const [context, setContext] = useState<AppContext>("live");
  const [liveTab, setLiveTab] = useState<LiveWorkspaceId>("board");
  const [statsSubTab, setStatsSubTab] = useState<StatsSubTab>("champions");
  const [libraryTab, setLibraryTab] = useState<LibraryTabId>("comps");
  const [collapsed, setCollapsed] = useState(false);
  const [riotPanelOpen, setRiotPanelOpen] = useState(false);
  const [riotSyncing, setRiotSyncing] = useState(false);
  const [showBoard, setShowBoard] = useState(true);
  const [compQuery, setCompQuery] = useState("");
  const [tierFilter, setTierFilter] = useState<TierFilter>("ALL");
  const [styleFilter, setStyleFilter] = useState<StyleFilter>("ALL");
  const [favorites, setFavorites] = useState<Set<string>>(() => loadFavorites());
  const [copiedSlug, setCopiedSlug] = useState<string | null>(null);
  const [copiedCodeSlug, setCopiedCodeSlug] = useState<string | null>(null);
  const [itemQuery, setItemQuery] = useState("");
  const [bagComponents, setBagComponents] = useState<string[]>([]);
  const [opponents, setOpponents] = useState<OpponentScoutingEntry[]>(() => loadOpponents());
  const [lobbyBoards, setLobbyBoards] = useState<LobbyScoutBoard[]>(() => loadLobbyBoards());
  const [compareOverrideBoards, setCompareOverrideBoards] = useState<LobbyScoutBoard[] | null>(null);
  const [compareMode, setCompareMode] = useState<"meta" | "lobby">("meta");
  const [seenChampionsInMatch, setSeenChampionsInMatch] = useState<string[]>([]);
  const [matchHistory, setMatchHistory] = useState<MatchHistoryPayload | null>(null);
  const [matchLoading, setMatchLoading] = useState(false);
  const [matchError, setMatchError] = useState<string | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [status, setStatus] = useState<{ text: string; isError: boolean } | null>(null);
  const lastStageRef = useRef<number>(0);

  const reportInfo = useCallback((text: string) => setStatus({ text, isError: false }), []);
  const reportError = useCallback((text: string) => setStatus({ text, isError: true }), []);

  const bootstrap = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const [snap, cat] = await Promise.all([invoke<OverlaySnapshot>("get_snapshot"), invoke<CatalogSummary>("get_catalog_summary")]);
      setSnapshot(snap); setCatalog(cat); setStatus(null);
      invoke<MatchHistoryPayload>("get_match_history").then(setMatchHistory).catch(() => {});
    } catch (err) { reportError(`Lỗi khởi tạo: ${String(err)}`); }
  }, [reportError]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    let disposed = false;
    (async () => {
      try {
        const [snap, cat] = await Promise.all([invoke<OverlaySnapshot>("get_snapshot"), invoke<CatalogSummary>("get_catalog_summary")]);
        if (disposed) return;
        setSnapshot(snap); setCatalog(cat);
        invoke<MatchHistoryPayload>("get_match_history").then((h) => { if (!disposed) setMatchHistory(h); }).catch(() => {});
        unlisten = await listen<OverlaySnapshot>("overlay:snapshot", (ev) => setSnapshot(ev.payload));
        if (disposed) unlisten();
      } catch (err) { if (!disposed) reportError(`Lỗi khởi tạo: ${String(err)}`); }
    })();
    return () => { disposed = true; if (unlisten) unlisten(); };
  }, [reportError]);

  useEffect(() => {
    if (!snapshot) return;
    const { round, shop, board } = snapshot.state;
    const isNewMatch = lastStageRef.current > 1 && round.stage === 1 && round.round <= 2;
    if (round.stage > 0) lastStageRef.current = round.stage;
    const incoming = [
      ...shop.map((s) => s.matchedApiName).filter((x): x is string => Boolean(x)),
      ...(board?.knownUnits ?? []).map((u) => u.apiName).filter(Boolean),
      ...(board?.inspectedUnit?.apiName ? [board.inspectedUnit.apiName] : []),
    ];
    if (!isNewMatch && incoming.length === 0) return;
    setSeenChampionsInMatch((prev) => {
      const base = isNewMatch ? [] : prev;
      const seen = new Set(base.map((x) => x.toLowerCase()));
      const next = [...base];
      for (const api of incoming) { const k = api.toLowerCase(); if (!seen.has(k)) { seen.add(k); next.push(api); } }
      return !isNewMatch && next.length === prev.length ? prev : next;
    });
  }, [snapshot]);

  const championByApi = useMemo(() => buildChampionByApi(catalog), [catalog]);
  const traitByName = useMemo(() => buildTraitByName(catalog), [catalog]);
  const augmentByName = useMemo(() => buildAugmentByName(catalog), [catalog]);
  const itemById = useMemo(() => buildItemById(catalog), [catalog]);
  const filteredComps = useMemo(() => filterMetaComps(catalog, compQuery, tierFilter, styleFilter, favorites, championByApi), [catalog, compQuery, tierFilter, styleFilter, favorites, championByApi]);
  const bagCounts = useMemo(() => { const m = new Map<string, number>(); for (const id of bagComponents) m.set(id, (m.get(id) ?? 0) + 1); return m; }, [bagComponents]);
  const pinnedBisItemIds = useMemo(() => { const s = new Set<string>(); for (const u of snapshot?.pinnedComp?.coreUnits ?? []) for (const it of u.items) s.add(it.id); return s; }, [snapshot?.pinnedComp]);
  const craftableItems = useMemo(() => {
    if (!catalog || bagComponents.length < 2) return [];
    return catalog.items.filter((it) => canCraftFromBag(it.recipe, bagCounts)).sort((a, b) => Number(pinnedBisItemIds.has(b.id)) - Number(pinnedBisItemIds.has(a.id)) || a.name.localeCompare(b.name));
  }, [catalog, bagComponents.length, bagCounts, pinnedBisItemIds]);
  const filteredItems = useMemo(() => {
    if (!catalog) return [];
    const q = itemQuery.trim().toLowerCase();
    return q ? catalog.items.filter((it) => it.name.toLowerCase().includes(q) || it.recipeNames.some((r) => r.toLowerCase().includes(q))) : catalog.items;
  }, [catalog, itemQuery]);

  const pinnedComp = snapshot?.pinnedComp;
  const normalized = useMemo(
    () => normalizeSnapshot(snapshot, catalog, { statusMsg: status?.isError ? status.text : null, opponentEntries: opponents, seenChampionsInMatch }),
    [snapshot, catalog, status, opponents, seenChampionsInMatch],
  );

  const effectiveLobbyBoards = useMemo<LobbyScoutBoard[]>(() => {
    if (compareOverrideBoards?.length) return compareOverrideBoards;
    const byId = new Map(lobbyBoards.map((b) => [b.playerId, b]));
    const liveMerged: LobbyScoutBoard[] = normalized.opponents.items.filter((o) => !o.isSelf).map((o) => {
      const s = byId.get(o.id);
      return { playerId: o.id, riotId: o.name, units: s?.units ?? [], traits: o.traits.length ? o.traits : (s?.traits ?? []), lastUpdatedRound: s?.lastUpdatedRound ?? null, contested: o.contested, note: o.note ?? s?.note };
    });
    if (liveMerged.some((b) => b.units.length > 0 || b.traits.length > 0 || Boolean(b.lastUpdatedRound)) || normalized.lobbyPlayers.length > 0) return liveMerged;
    return matchHistory?.matches[0] ? matchRecordToLobbyBoards(matchHistory.matches[0], catalog) : liveMerged;
  }, [compareOverrideBoards, lobbyBoards, normalized.opponents.items, normalized.lobbyPlayers.length, matchHistory, catalog]);

  const liveBoardSummary = useMemo(() => !snapshot ? undefined : ({
    label: `Bàn của bạn (${normalized.player.riotId})`,
    units: normalized.board.knownUnits.map((u) => ({ apiName: u.apiName, name: u.name, cost: u.cost })),
    traits: normalized.board.observedTraits.map((t) => ({ name: t.name, count: t.count })),
    roundLabel: normalized.round.display,
  }), [snapshot, normalized]);

  const safeIpc = <T,>(cmd: string, args: Record<string, unknown> | undefined, errLabel: string, onOk?: (res: T) => void) => {
    invoke<T>(cmd, args).then((res) => onOk?.(res)).catch((err) => reportError(`${errLabel}: ${String(err)}`));
  };
  const persistJson = (key: string, val: unknown, err: string) => { try { localStorage.setItem(key, JSON.stringify(val)); } catch { reportError(err); } };

  function toggleFavorite(slug: string) {
    setFavorites((prev) => { const next = new Set(prev); next.has(slug) ? next.delete(slug) : next.add(slug); persistJson(FAVORITES_KEY, [...next], "Không lưu được danh sách đội hình yêu thích."); return next; });
  }

  function updateOpponent(id: string, patch: Partial<OpponentScoutingEntry>, base?: OpponentScoutingEntry) {
    setOpponents((prev) => {
      const next = prev.some((o) => o.id === id)
        ? prev.map((o) => (o.id === id ? { ...o, ...patch } : o))
        : [...prev, { id, name: base?.name ?? id, hp: base?.hp ?? null, level: base?.level ?? null, traits: base?.traits ?? [], contested: base?.contested ?? false, note: base?.note ?? "", status: "manual" as const, ...patch }];
      persistJson(OPPONENTS_KEY, next, "Không lưu được ghi chú soi nhà.");
      return next;
    });
  }

  function stampOpponentBoard(opp: OpponentScoutingEntry, includeInspected: boolean) {
    const rt = snapshot ? formatRound(snapshot.state.round) : "--";
    const stamped = rt !== "--" ? rt : "Thủ công";
    const inspected = includeInspected ? normalized.board.inspectedUnit : null;
    const obsTraits = includeInspected ? normalized.board.observedTraits.map((t) => t.name) : [];
    setLobbyBoards((prev) => {
      const cur = prev.find((b) => b.playerId === opp.id);
      const entry: LobbyScoutBoard = {
        playerId: opp.id, riotId: opp.name,
        units: [...new Set([...(cur?.units ?? []), ...(inspected ? [inspected.name] : [])])],
        traits: [...new Set([...(opp.traits.length ? opp.traits : (cur?.traits ?? [])), ...obsTraits])],
        lastUpdatedRound: stamped, contested: opp.contested, note: opp.note,
      };
      const next = cur ? prev.map((b) => (b.playerId === opp.id ? entry : b)) : [...prev, entry];
      persistJson(LOBBY_BOARDS_KEY, next, "Không lưu được dữ liệu soi 8 nhà.");
      return next;
    });
    if (obsTraits.length > 0) updateOpponent(opp.id, { traits: [...new Set([...opp.traits, ...obsTraits])], status: "manual" }, opp);
    setCompareOverrideBoards(null);
    reportInfo(`Đã cập nhật ${opp.name} (${stamped})`);
  }

  function resetOpponents() {
    setOpponents(defaultOpponents()); setLobbyBoards([]); setCompareOverrideBoards(null);
    try { localStorage.removeItem(OPPONENTS_KEY); localStorage.removeItem(LOBBY_BOARDS_KEY); } catch { reportError("Không xóa được dữ liệu soi nhà đã lưu."); }
  }

  const copyText = (text: string, errLabel: string, onOk: () => void) => {
    navigator.clipboard.writeText(text).then(onOk).catch((e) => reportError(`${errLabel}: ${String(e)}`));
  };
  const copyCompSummary = (comp: MetaComp) => {
    const carries = comp.coreUnits.filter((u) => u.items.length > 0).map((u) => `${u.name} (${u.items.map((i) => i.name).join(", ")})`);
    const text = [`[${comp.tier}] ${comp.title} - ${formatViStyle(comp.style)}`, `Đội hình: ${comp.coreUnits.map((u) => u.name).join(", ")}`, carries.length ? `Đồ chuẩn: ${carries.join(" | ")}` : "", comp.augments.length ? `Lõi: ${comp.augments.slice(0, 4).join(", ")}` : ""].filter(Boolean).join("\n");
    copyText(text, "Không sao chép được tóm tắt bài", () => { setCopiedSlug(comp.slug); setTimeout(() => setCopiedSlug(null), 1600); });
  };
  const copyTeamPlannerCode = (comp: MetaComp) => {
    if (comp.teamPlannerCode) copyText(comp.teamPlannerCode, "Không sao chép được mã Team Planner", () => { setCopiedCodeSlug(comp.slug); setTimeout(() => setCopiedCodeSlug(null), 1800); });
  };
  const pinComp = (slug: string | null) => safeIpc<OverlaySnapshot>("pin_comp", { slug }, "Không ghim được bài", setSnapshot);

  const runRiotSync = async (preSave?: { riotId: string; region: string; apiKey: string; clearApiKey?: boolean }) => {
    setRiotSyncing(true); setStatus(null);
    try {
      if (preSave) setSnapshot(await invoke<OverlaySnapshot>("set_riot_player", { riotId: preSave.riotId, region: preSave.region || null, apiKey: preSave.clearApiKey ? null : (preSave.apiKey.trim() || null), clearApiKey: preSave.clearApiKey ?? false }));
      const synced = await invoke<OverlaySnapshot>("sync_riot_player");
      setSnapshot(synced);
      reportInfo(synced.state.player?.statusMessage || `Đã đồng bộ Riot API cho ${synced.state.player?.riotId ?? normalized.player.riotId}`);
    } catch (err) { reportError(`Đồng bộ Riot API thất bại: ${String(err)}`); } finally { setRiotSyncing(false); }
  };

  const handleRefreshMatchHistory = async () => {
    setMatchLoading(true); setMatchError(null);
    try {
      const payload = await invoke<MatchHistoryPayload>("refresh_match_history", { count: 10 });
      setMatchHistory(payload);
      if (payload.statusMessage) reportInfo(payload.statusMessage);
    } catch (err) { const msg = String(err); setMatchError(msg); reportError(`Không tải được lịch sử đấu: ${msg}`); } finally { setMatchLoading(false); }
  };

  const handleSyncPatch = async () => {
    setSyncing(true); setStatus(null);
    try { const updated = await invoke<CatalogSummary>("sync_dataset"); setCatalog(updated); reportInfo(`Đã đồng bộ dữ liệu Riot ${updated.patch} (${updated.totalComps} bài)`); } catch (err) { reportError(`Đồng bộ thất bại: ${String(err)}`); } finally { setSyncing(false); }
  };

  if (!snapshot) {
    return (
      <div className="ctrl-shell m-2 space-y-2.5 p-4 text-[13px]">
        <div className="flex items-center justify-between gap-2">
          <span className="ctrl-h2 text-[16px]">TFT Overlay VN</span>
          <DataStatusBadge status={status?.isError ? "failed" : "missing"} />
        </div>
        <p className="text-[12px] text-[#5A555C]">
          {isTauriRuntime() ? `Đang khởi động Live Client API, Spatial HUD & PaddleOCR cho ${normalized.player.riotId} (${normalized.player.region.toUpperCase()})...` : "Đang mở ở chế độ trình duyệt (chạy qua Tauri để kích hoạt đầy đủ 2 cửa sổ Spatial HUD)."}
        </p>
        {status && <ErrorState title="Không thể khởi tạo phiên Overlay" message={status.text} onRetry={isTauriRuntime() ? bootstrap : undefined} />}
      </div>
    );
  }

  const { clickThrough, debugBoxes = false, boardGuide = true } = snapshot;
  const decisionCraftableItems = craftableItems.map((it) => ({ id: it.id, name: it.name, isBis: pinnedBisItemIds.has(it.id) }));
  const itemsTabProps = {
    componentItems: catalog?.componentItems ?? [], bagComponents, craftableItems, filteredItems, pinnedBisItemIds, itemById, itemQuery,
    onAddComponent: (id: string) => bagComponents.length < 10 && setBagComponents((prev) => [...prev, id]),
    onRemoveBagIndex: (idx: number) => setBagComponents((prev) => prev.filter((_, i) => i !== idx)),
    onClearBag: () => setBagComponents([]), onQueryChange: setItemQuery,
  };
  const openMatchCompare = (match: MatchRecord) => { setCompareOverrideBoards(matchRecordToLobbyBoards(match, catalog)); setCompareMode("lobby"); setContext("library"); setLibraryTab("compare"); };

  return (
    <div className={`ctrl-shell flex h-full w-full flex-col overflow-hidden transition-opacity ${clickThrough ? "opacity-85" : "opacity-100"}`}>
      <LiveHudStrip
        snapshot={snapshot} normalized={normalized} context={context} onContextChange={setContext} collapsed={collapsed}
        riotPanelOpen={riotPanelOpen} onToggleRiotPanel={() => setRiotPanelOpen((v) => !v)}
        riotSyncing={riotSyncing} onSaveAndSyncRiot={(riotId, region, apiKey) => runRiotSync({ riotId, region, apiKey })} onSyncRiot={() => runRiotSync()}
        onClearApiKey={() => runRiotSync({ riotId: normalized.player.riotId, region: normalized.player.region, apiKey: "", clearApiKey: true })}
        statusMsg={status?.text ?? null} statusIsError={status?.isError ?? false} onDismissStatus={() => setStatus(null)}
        onToggleDebugBoxes={() => safeIpc("set_debug_boxes", { enabled: !debugBoxes }, "Không đổi được khung kiểm tra HUD")}
        onToggleBoardGuide={() => safeIpc("set_board_guide", { enabled: !boardGuide }, "Không đổi được Ghost Hex")}
        onToggleClickThrough={() => safeIpc("set_click_through", { enabled: !clickThrough }, "Không đổi được xuyên chuột")}
        onToggleCollapsed={async () => { const next = !collapsed; try { if (isTauriRuntime()) await invoke("set_overlay_collapsed", { collapsed: next }); setCollapsed(next); } catch (e) { reportError(`Không đổi được kích thước cửa sổ: ${String(e)}`); } }}
        onHideOverlay={() => safeIpc("hide_overlay", undefined, "Không ẩn được Overlay")}
      />

      {!collapsed && (
        <div className="flex min-h-0 flex-1 flex-col">
          {context === "live" && (
            <>
              <div role="tablist" aria-label="Không gian phân tích trực tiếp" className="flex shrink-0 flex-wrap items-center gap-1 border-b border-[#DEDADD] bg-white px-2.5 py-1.5">
                {LIVE_WORKSPACES.map((ws, idx) => {
                  const Icon = ws.icon; const active = liveTab === ws.id;
                  return (
                    <button key={ws.id} type="button" role="tab" aria-selected={active} onClick={() => setLiveTab(ws.id)} onKeyDown={(e) => cycleTab(e, LIVE_WORKSPACES, idx, setLiveTab)}
                      className={`inline-flex min-h-[30px] items-center gap-1.5 rounded-[4px] border px-2.5 py-1 text-[11px] font-bold tracking-[0.03em] transition-colors ${active ? "border-[#191719] bg-[#191719] text-white" : "border-[#DEDADD] bg-[#F5F3F0] text-[#29262A] hover:border-[#191719] hover:bg-white"}`}>
                      <span className={`ctrl-num rounded-[2px] px-1 text-[11px] font-bold ${active ? "bg-[#B82035] text-white" : "bg-[#DEDADD] text-[#191719]"}`}>{ws.num}</span>
                      <Icon size={13} aria-hidden="true" /><span>{ws.label}</span>
                    </button>
                  );
                })}
              </div>

              <main className="min-h-0 min-w-0 flex-1 overflow-y-auto">
                <LiveTelemetryPanel snapshot={snapshot} normalized={normalized} augmentByName={augmentByName} onScanAugments={() => safeIpc<OverlaySnapshot>("scan_augments_now", undefined, "Không quét được 3 Lõi", setSnapshot)} />
                <div className="p-3">
                  {liveTab === "board" && <BoardWorkspace snapshot={snapshot} normalized={normalized} championByApi={championByApi} itemById={itemById} traitByName={traitByName} onOpenLibrary={() => { setContext("library"); setLibraryTab("comps"); }} />}
                  {liveTab === "stats" && (
                    <StatisticsWorkspace snapshot={snapshot} normalized={normalized} catalog={catalog} subTab={statsSubTab} onSubTabChange={setStatsSubTab} championByApi={championByApi} itemById={itemById} traitByName={traitByName} itemsTabProps={itemsTabProps} lobbyBoards={lobbyBoards}
                      onUpdateOpponent={updateOpponent} onAssignInspectedToOpponent={(o) => stampOpponentBoard(o, true)} onStampOpponentRound={(o) => stampOpponentBoard(o, false)}
                      onResetOpponents={resetOpponents} onOpenRiotPanel={() => setRiotPanelOpen(true)} onCompareLobbyBoards={() => { setCompareOverrideBoards(null); setCompareMode("lobby"); setContext("library"); setLibraryTab("compare"); }} />
                  )}
                  {liveTab === "decision" && <DecisionWorkspace snapshot={snapshot} normalized={normalized} statusMsg={status?.isError ? status.text : null} riotSyncing={riotSyncing} bagComponents={bagComponents} craftableItems={decisionCraftableItems} onOpenOpponents={() => { setLiveTab("stats"); setStatsSubTab("opponents"); }} onOpenRiotPanel={() => setRiotPanelOpen(true)} onSyncRiot={() => runRiotSync()} />}
                  {liveTab === "history" && <MatchHistoryPanel matchHistory={matchHistory} player={normalized.player} catalog={catalog} loading={matchLoading} errorMsg={matchError} onRefresh={handleRefreshMatchHistory} onOpenRiotPanel={() => setRiotPanelOpen(true)} onCompareMatchBoards={openMatchCompare} />}
                </div>
              </main>
            </>
          )}

          {context === "library" && (
            <>
              <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-[#DEDADD] bg-white px-2.5 py-1.5">
                <div role="tablist" aria-label="Danh mục thư viện đội hình" className="flex flex-wrap items-center gap-1">
                  {LIBRARY_TABS.map((t, idx) => {
                    const Icon = t.icon; const active = libraryTab === t.id;
                    return (
                      <button key={t.id} type="button" role="tab" aria-selected={active} onClick={() => setLibraryTab(t.id)} onKeyDown={(e) => cycleTab(e, LIBRARY_TABS, idx, setLibraryTab)}
                        className={`inline-flex min-h-[28px] items-center gap-1.5 rounded-[4px] border px-2.5 py-1 text-[12px] font-semibold transition-colors ${active ? "border-[#191719] bg-[#191719] text-white" : "border-[#DEDADD] bg-[#F5F3F0] text-[#29262A] hover:border-[#191719] hover:bg-white"}`}>
                        <Icon size={13} aria-hidden="true" /><span>{t.label}</span>
                      </button>
                    );
                  })}
                </div>
                <div className="flex items-center gap-2">
                  <span className="ctrl-num text-[11px] font-medium text-[#5A555C]">Mùa {catalog?.setNumber ?? "--"} · {catalog?.patch ?? "--"}</span>
                  <button type="button" disabled={syncing} onClick={handleSyncPatch} className="ctrl-btn min-h-[28px] px-2 text-[11px]">
                    <RefreshCw size={12} aria-hidden="true" className={syncing ? "animate-spin" : ""} /><span>{syncing ? "Đang tải..." : "Cập nhật Patch"}</span>
                  </button>
                </div>
              </div>

              <main className="min-h-0 min-w-0 flex-1 overflow-y-auto p-3">
                <div hidden={libraryTab === "board"}>
                  {libraryTab === "comps" && <CompsTab catalog={catalog} pinnedComp={pinnedComp} suggestedComps={snapshot.suggestedComps} filteredComps={filteredComps} championByApi={championByApi} itemById={itemById} augmentByName={augmentByName} traitByName={traitByName} favorites={favorites} showBoard={showBoard} compQuery={compQuery} tierFilter={tierFilter} styleFilter={styleFilter} copiedSlug={copiedSlug} copiedCodeSlug={copiedCodeSlug} onToggleBoard={() => setShowBoard((v) => !v)} onQueryChange={setCompQuery} onTierChange={setTierFilter} onStyleChange={setStyleFilter} onToggleFavorite={toggleFavorite} onPin={pinComp} onCopySummary={copyCompSummary} onCopyTeamCode={copyTeamPlannerCode} />}
                  {libraryTab === "compare" && catalog && <CompareComps key={compareMode} catalog={catalog} initialLeftSlug={pinnedComp?.slug} initialMode={compareMode} defaultOpen liveBoardSummary={liveBoardSummary} lobbyBoards={effectiveLobbyBoards} />}
                  {libraryTab === "pivot" && catalog && (
                    <PivotFinder catalog={catalog} onPin={(slug) => pinComp(slug)} defaultOpen
                      liveBoardUnits={normalized.board.knownUnits.map((u) => ({ apiName: u.apiName, name: u.name }))}
                      liveTraits={normalized.board.observedTraits.map((t) => ({ name: t.name, count: t.count }))}
                      seenChampionsInMatch={seenChampionsInMatch}
                      liveAugments={normalized.augments.items.map((a) => a.name).filter((n): n is string => Boolean(n))}
                      liveShopUnits={normalized.shop.items.map((s) => s.apiName).filter((n): n is string => Boolean(n))} liveItems={normalized.board.observedItems.map((i) => i.id)}
                      onResetMatchSeen={() => setSeenChampionsInMatch([])} />
                  )}
                  {libraryTab === "items" && <ItemsTab {...itemsTabProps} />}
                  {libraryTab === "reference" && <ReferenceTab catalog={catalog} />}
                </div>
                {catalog && <div hidden={libraryTab !== "board"}><BoardBuilder key={catalog.setNumber} catalog={catalog} costClass={costTileClass} /></div>}
              </main>
            </>
          )}
        </div>
      )}
    </div>
  );
}
