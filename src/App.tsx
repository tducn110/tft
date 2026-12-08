import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import BoardBuilder from "./BoardBuilder";
import PivotFinder from "./PivotFinder";
import {
  Activity,
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  Crosshair,
  EyeOff,
  Grid,
  Heart,
  KeyRound,
  Lock,
  Pin,
  PinOff,
  Plus,
  RefreshCw,
  Search,
  SlidersHorizontal,
  Sparkles,
  Swords,
  Trash2,
  Unlock,
  Wrench,
} from "lucide-react";
import type {
  CatalogSummary,
  ChampionInfo,
  CompUnit,
  DataSourceMode,
  HudCalibration,
  ItemInfo,
  MetaComp,
  OcrDiagnostic,
  OverlaySnapshot,
} from "./types";

type TabId = "comps" | "board" | "items" | "calibrate";
type TierFilter = "ALL" | "S" | "A" | "B" | "FAV";
type StyleFilter = "ALL" | "REROLL" | "FAST8" | "FAST9";

const FAVORITES_KEY = "tft_overlay_favorite_comps_v1";
const WIDGETS_KEY = "tft_overlay_widgets_v1";
const WIDGET_LABELS = { stats: "Chỉ số trận", economy: "Kinh tế", odds: "Tỷ lệ shop", shop: "Tướng trong shop", augments: "Lõi nâng cấp" };
type Widget = keyof typeof WIDGET_LABELS;

function hiddenWidgets(): Widget[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(WIDGETS_KEY) ?? "[]");
    return Array.isArray(value) ? value.filter(key => typeof key === "string" && Object.prototype.hasOwnProperty.call(WIDGET_LABELS, key)) : [];
  } catch { return []; }
}

function costClassFor(cost: number): string {
  if (cost >= 5) return "border-amber-400/80 text-amber-300";
  if (cost === 4) return "border-fuchsia-500/70 text-fuchsia-300";
  if (cost === 3) return "border-sky-500/70 text-sky-300";
  if (cost === 2) return "border-emerald-500/70 text-emerald-300";
  return "border-slate-500/60 text-slate-200";
}

function costBgFor(cost: number): string {
  if (cost >= 5) return "border-amber-400/80 bg-amber-500/20 text-amber-200";
  if (cost === 4) return "border-fuchsia-400/75 bg-fuchsia-500/20 text-fuchsia-200";
  if (cost === 3) return "border-sky-400/75 bg-sky-500/20 text-sky-200";
  if (cost === 2) return "border-emerald-400/75 bg-emerald-500/20 text-emerald-200";
  return "border-slate-500/70 bg-slate-800/90 text-slate-200";
}

const TIER_BADGE: Record<string, string> = {
  S: "bg-amber-500/20 text-amber-300 border-amber-400/40",
  A: "bg-sky-500/20 text-sky-300 border-sky-400/40",
  B: "bg-emerald-500/20 text-emerald-300 border-emerald-400/40",
  C: "bg-slate-600/30 text-slate-300 border-slate-500/40",
};

const ODDS_COLORS = [
  "text-slate-300",
  "text-emerald-300",
  "text-sky-300",
  "text-fuchsia-300",
  "text-amber-300",
];

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function canCraftFromBag(recipe: string[], bagCounts: Map<string, number>): boolean {
  if (recipe.length !== 2) return false;
  if (recipe[0] === recipe[1]) {
    return (bagCounts.get(recipe[0]) ?? 0) >= 2;
  }
  return (bagCounts.get(recipe[0]) ?? 0) >= 1 && (bagCounts.get(recipe[1]) ?? 0) >= 1;
}

function formatViStyle(style: string): string {
  const s = style.toLowerCase();
  if (s.includes("reroll")) return `Reroll (${style})`;
  if (s.includes("fast 9")) return "Fast 9 (Lên cấp 9)";
  if (s.includes("fast 8")) return "Up cấp 8 (Chủ lực 4v)";
  return style || "Linh hoạt";
}

function matchesStyleFilter(style: string, filter: StyleFilter): boolean {
  if (filter === "ALL") return true;
  const s = style.toLowerCase();
  if (filter === "REROLL") return s.includes("reroll");
  if (filter === "FAST8") return s.includes("fast 8");
  if (filter === "FAST9") return s.includes("fast 9");
  return true;
}

function loadFavorites(): Set<string> {
  try {
    const raw = localStorage.getItem(FAVORITES_KEY);
    if (!raw) return new Set();
    const arr = JSON.parse(raw);
    return Array.isArray(arr) ? new Set(arr) : new Set();
  } catch {
    return new Set();
  }
}

export default function App() {
  const [snapshot, setSnapshot] = useState<OverlaySnapshot | null>(null);
  const [catalog, setCatalog] = useState<CatalogSummary | null>(null);
  const [tab, setTab] = useState<TabId>("comps");
  const [collapsed, setCollapsed] = useState(false);
  const [showBoard, setShowBoard] = useState(true);
  const [compQuery, setCompQuery] = useState("");
  const [tierFilter, setTierFilter] = useState<TierFilter>("ALL");
  const [styleFilter, setStyleFilter] = useState<StyleFilter>("ALL");
  const [favorites, setFavorites] = useState<Set<string>>(() => loadFavorites());
  const [copiedSlug, setCopiedSlug] = useState<string | null>(null);
  const [copiedCodeSlug, setCopiedCodeSlug] = useState<string | null>(null);
  const [itemQuery, setItemQuery] = useState("");
  const [bagComponents, setBagComponents] = useState<string[]>([]);
  const [syncing, setSyncing] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [diag, setDiag] = useState<OcrDiagnostic | null>(null);
  const [hidden, setHidden] = useState(hiddenWidgets);

  function toggleWidget(widget: Widget) {
    const next = hidden.includes(widget) ? hidden.filter(key => key !== widget) : [...hidden, widget];
    try {
      localStorage.setItem(WIDGETS_KEY, JSON.stringify(next));
      setHidden(next);
    } catch { setStatusMsg("Không lưu được cài đặt hiển thị"); }
  }

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }

    let unlisten: (() => void) | undefined;
    let disposed = false;
    (async () => {
      try {
        const [snap, cat] = await Promise.all([
          invoke<OverlaySnapshot>("get_snapshot"),
          invoke<CatalogSummary>("get_catalog_summary"),
        ]);
        if (disposed) return;
        setSnapshot(snap);
        setCatalog(cat);
        unlisten = await listen<OverlaySnapshot>("overlay:snapshot", (ev) => {
          setSnapshot(ev.payload);
        });
        if (disposed) unlisten();
      } catch (err) {
        if (!disposed) setStatusMsg(`Lỗi khởi tạo: ${String(err)}`);
      }
    })();

    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, []);

  const championByApiMap = useMemo(() => {
    const map = new Map<string, ChampionInfo>();
    if (catalog) {
      for (const ch of catalog.champions) {
        map.set(ch.id.toLowerCase(), ch);
      }
    }
    return map;
  }, [catalog]);

  const traitBreakpointsMap = useMemo(() => {
    const map = new Map<string, number[]>();
    if (catalog) {
      for (const tr of catalog.traits) {
        map.set(tr.name, tr.breakpoints);
      }
    }
    return map;
  }, [catalog]);

  const itemRecipeMap = useMemo(() => {
    const map = new Map<string, ItemInfo>();
    if (catalog) {
      for (const it of catalog.items) {
        map.set(it.id, it);
      }
    }
    return map;
  }, [catalog]);

  const filteredComps = useMemo(() => {
    if (!catalog) return [];
    const q = compQuery.trim().toLowerCase();
    return catalog.comps
      .filter((c) => {
        if (tierFilter === "FAV" && !favorites.has(c.slug)) return false;
        if (tierFilter !== "ALL" && tierFilter !== "FAV" && c.tier !== tierFilter) {
          return false;
        }
        if (!matchesStyleFilter(c.style, styleFilter)) return false;
        if (!q) return true;
        return (
          c.title.toLowerCase().includes(q) ||
          c.style.toLowerCase().includes(q) ||
          c.coreUnits.some((u) => {
            if (u.name.toLowerCase().includes(q)) return true;
            const info = championByApiMap.get(u.apiName.toLowerCase());
            return info ? info.traits.some((t) => t.toLowerCase().includes(q)) : false;
          }) ||
          c.augments.some((a) => a.toLowerCase().includes(q))
        );
      })
      .slice(0, 30);
  }, [catalog, compQuery, tierFilter, styleFilter, favorites, championByApiMap]);

  const bagCounts = useMemo(() => {
    const map = new Map<string, number>();
    for (const id of bagComponents) {
      map.set(id, (map.get(id) ?? 0) + 1);
    }
    return map;
  }, [bagComponents]);

  const pinnedBisItemIds = useMemo(() => {
    const set = new Set<string>();
    if (snapshot?.pinnedComp) {
      for (const u of snapshot.pinnedComp.coreUnits) {
        for (const it of u.items) {
          set.add(it.id);
        }
      }
    }
    return set;
  }, [snapshot?.pinnedComp]);

  const craftableItems = useMemo(() => {
    if (!catalog || bagComponents.length < 2) return [];
    return catalog.items
      .filter((it) => canCraftFromBag(it.recipe, bagCounts))
      .sort((a, b) => {
        const aBis = pinnedBisItemIds.has(a.id) ? 1 : 0;
        const bBis = pinnedBisItemIds.has(b.id) ? 1 : 0;
        return bBis - aBis || a.name.localeCompare(b.name);
      });
  }, [catalog, bagComponents.length, bagCounts, pinnedBisItemIds]);

  const filteredItems = useMemo(() => {
    if (!catalog) return [];
    const q = itemQuery.trim().toLowerCase();
    if (!q) return catalog.items;
    return catalog.items.filter(
      (it) =>
        it.name.toLowerCase().includes(q) ||
        it.recipeNames.some((r) => r.toLowerCase().includes(q)),
    );
  }, [catalog, itemQuery]);

  function toggleFavorite(slug: string) {
    setFavorites((prev) => {
      const next = new Set(prev);
      if (next.has(slug)) next.delete(slug);
      else next.add(slug);
      try {
        localStorage.setItem(FAVORITES_KEY, JSON.stringify([...next]));
      } catch {
        // ignore storage quota errors
      }
      return next;
    });
  }

  async function copyCompSummary(comp: MetaComp) {
    const carries = comp.coreUnits
      .filter((u) => u.items.length > 0)
      .map((u) => `${u.name} (${u.items.map((i) => i.name).join(", ")})`);
    const allUnits = comp.coreUnits.map((u) => u.name).join(", ");
    const text = [
      `[${comp.tier}] ${comp.title} - ${formatViStyle(comp.style)}`,
      `Đội hình: ${allUnits}`,
      carries.length > 0 ? `Đồ chuẩn: ${carries.join(" | ")}` : "",
      comp.augments.length > 0 ? `Lõi: ${comp.augments.slice(0, 4).join(", ")}` : "",
    ]
      .filter(Boolean)
      .join("\n");
    try {
      await navigator.clipboard.writeText(text);
      setCopiedSlug(comp.slug);
      setTimeout(() => setCopiedSlug(null), 1600);
    } catch {
      // clipboard fallback ignored
    }
  }

  async function copyTeamPlannerCode(comp: MetaComp) {
    if (!comp.teamPlannerCode) return;
    try {
      await navigator.clipboard.writeText(comp.teamPlannerCode);
      setCopiedCodeSlug(comp.slug);
      setTimeout(() => setCopiedCodeSlug(null), 1800);
    } catch {
      // clipboard fallback ignored
    }
  }

  async function toggleCollapsed() {
    const next = !collapsed;
    try {
      if (isTauriRuntime()) {
        await invoke("set_overlay_collapsed", { collapsed: next });
      }
      setCollapsed(next);
    } catch (err) {
      setStatusMsg(`Không đổi được kích thước: ${String(err)}`);
    }
  }

  async function toggleClickThrough() {
    if (!snapshot) return;
    try {
      await invoke("set_click_through", { enabled: !snapshot.clickThrough });
    } catch (err) { setStatusMsg(`Không đổi được xuyên chuột: ${String(err)}`); }
  }

  async function toggleSourceMode() {
    if (!snapshot) return;
    const next: DataSourceMode =
      snapshot.state.source === "live" ? "mock" : "live";
    const updated = await invoke<OverlaySnapshot>("set_source_mode", {
      mode: next,
    });
    setSnapshot(updated);
  }

  async function stepMock() {
    const updated = await invoke<OverlaySnapshot>("step_mock_scenario");
    setSnapshot(updated);
  }

  async function pinComp(slug: string | null) {
    try {
      const updated = await invoke<OverlaySnapshot>("pin_comp", { slug });
      setSnapshot(updated);
    } catch (err) { setStatusMsg(`Không ghim được bài: ${String(err)}`); }
  }

  async function updateCal(next: HudCalibration) {
    try {
      const updated = await invoke<OverlaySnapshot>("update_calibration", { cal: next });
      setSnapshot(updated);
    } catch (err) { setStatusMsg(`Không lưu được tinh chỉnh: ${String(err)}`); }
  }

  async function resetCal() {
    try {
      const updated = await invoke<OverlaySnapshot>("reset_calibration");
      setSnapshot(updated);
    } catch (err) { setStatusMsg(`Không đặt lại được tinh chỉnh: ${String(err)}`); }
  }

  async function runOcrDiagnostic() {
    try {
      const res = await invoke<OcrDiagnostic>("diagnose_ocr");
      setDiag(res);
    } catch (err) { setStatusMsg(`Không kiểm tra được OCR: ${String(err)}`); }
  }

  async function handleSync() {
    setSyncing(true);
    setStatusMsg(null);
    try {
      const updated = await invoke<CatalogSummary>("sync_dataset");
      setCatalog(updated);
      setStatusMsg(`Đã đồng bộ dữ liệu Riot ${updated.patch} (${updated.totalComps} bài)`);
    } catch (err) {
      setStatusMsg(`Đồng bộ thất bại: ${String(err)}`);
    } finally {
      setSyncing(false);
    }
  }

  function addComponentToBag(id: string) {
    if (bagComponents.length >= 10) return;
    setBagComponents((prev) => [...prev, id]);
  }

  function removeBagIndex(idx: number) {
    setBagComponents((prev) => prev.filter((_, i) => i !== idx));
  }

  const pinnedComp = snapshot?.pinnedComp;

  const pinnedTraitsSummary = useMemo(() => {
    if (!pinnedComp) return [];
    const counts = new Map<string, number>();
    const seenChamps = new Set<string>();
    for (const u of pinnedComp.coreUnits) {
      const low = u.apiName.toLowerCase();
      if (seenChamps.has(low)) continue;
      seenChamps.add(low);
      const info = championByApiMap.get(low);
      if (!info) continue;
      for (const tr of info.traits) {
        counts.set(tr, (counts.get(tr) ?? 0) + 1);
      }
    }
    return [...counts.entries()]
      .map(([name, count]) => {
        const bps = traitBreakpointsMap.get(name) ?? [];
        const activeTierIdx = bps.reduce(
          (acc, bp, idx) => (count >= bp ? idx : acc),
          -1,
        );
        return { name, count, bps, activeTierIdx };
      })
      .filter((t) => t.activeTierIdx >= 0 || t.count >= 2)
      .sort((a, b) => b.activeTierIdx - a.activeTierIdx || b.count - a.count)
      .slice(0, 7);
  }, [pinnedComp, championByApiMap, traitBreakpointsMap]);

  const pinnedUnlocks = useMemo(() => {
    if (!pinnedComp) return [];
    const out: { id: string; name: string; hint: string }[] = [];
    for (const u of pinnedComp.coreUnits) {
      const info = championByApiMap.get(u.apiName.toLowerCase());
      if (info?.unlockHint && !out.some((x) => x.id === info.id)) {
        out.push({ id: info.id, name: info.name, hint: info.unlockHint });
      }
    }
    return out;
  }, [pinnedComp, championByApiMap]);

  if (!snapshot) {
    return (
      <div className="m-1 rounded-xl border border-slate-700/70 bg-slate-950/90 p-3 text-xs text-slate-300 shadow-xl backdrop-blur-md">
        <div className="font-semibold text-amber-300">TFT Overlay VN</div>
        <p className="mt-1 text-slate-400">
          {isTauriRuntime()
            ? "Đang khởi động Live Client API & PaddleOCR..."
            : "Đang mở ở chế độ trình duyệt (chạy qua `npm run tauri dev` hoặc file .exe để dùng đầy đủ Tauri HUD)."}
        </p>
        {statusMsg && <p className="mt-1 text-rose-400">{statusMsg}</p>}
      </div>
    );
  }

  const {
    state,
    economy,
    rollOdds,
    suggestedComps,
    calibration,
    clickThrough,
  } = snapshot;
  const roundLabel =
    state.round.stage > 0 ? `${state.round.stage}-${state.round.round}` : "--";

  const sortedCoreUnits = pinnedComp
    ? [...pinnedComp.coreUnits].sort(
        (a, b) => b.items.length - a.items.length || b.cost - a.cost,
      )
    : [];

  return (
    <div
      className={`flex h-full w-full flex-col rounded-xl border transition-opacity ${
        clickThrough
          ? "border-amber-400/35 bg-slate-950/70 opacity-85"
          : "border-slate-700/80 bg-slate-950/88"
      } shadow-2xl backdrop-blur-md`}
    >
      {/* Drag Bar & Overlay Controls */}
      <div
        data-tauri-drag-region={!clickThrough ? true : undefined}
        className="flex items-center justify-between gap-1 rounded-t-xl border-b border-slate-800/80 bg-slate-900/85 px-2.5 py-1.5 cursor-move"
      >
        <div
          data-tauri-drag-region={!clickThrough ? true : undefined}
          className="flex items-center gap-1.5"
        >
          <span
            className={`h-2 w-2 rounded-full ${
              state.source === "mock"
                ? "bg-sky-400"
                : state.connected
                  ? "bg-emerald-400"
                  : "bg-slate-500"
            }`}
          />
          <span className="text-[11px] font-bold tracking-wide text-amber-300">
            TFT OVERLAY
          </span>
          <span className="rounded bg-slate-800 px-1.5 py-0.5 text-[10px] text-slate-300">
            {state.source === "mock"
              ? "DEMO"
              : state.ocrActive
                ? `OCR ${state.ocrLatencyMs}ms`
                : state.liveApiConnected
                  ? "LIVE API"
                  : "CHỜ TFT"}
          </span>
        </div>

        <div className="flex items-center gap-1">
          <button
            onClick={toggleSourceMode}
            title="Chuyển Live / Demo Mock"
            className="rounded px-1.5 py-0.5 text-[10px] font-medium text-slate-300 hover:bg-slate-800"
          >
            {state.source === "mock" ? "Live" : "Demo"}
          </button>
          <button
            onClick={toggleClickThrough}
            title="Bật/Tắt xuyên chuột (F9)"
            className={`flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px] font-medium ${
              clickThrough
                ? "bg-amber-500/25 text-amber-300"
                : "bg-slate-800 text-slate-200 hover:bg-slate-700"
            }`}
          >
            {clickThrough ? <Lock size={11} /> : <Unlock size={11} />}
            <span>{clickThrough ? "F9 Mở" : "F9"}</span>
          </button>
          <button
            onClick={toggleCollapsed}
            title="Thu gọn / Mở rộng"
            className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
          >
            {collapsed ? <ChevronDown size={13} /> : <ChevronUp size={13} />}
          </button>
          <button
            onClick={() => invoke("hide_overlay").catch(() => {})}
            title="Ẩn Overlay (Ctrl+Shift+T để hiện lại)"
            className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-100"
          >
            <EyeOff size={12} />
          </button>
        </div>
      </div>

      {statusMsg && <p role="status" className="px-2.5 py-1 text-[10px] text-slate-200">{statusMsg}</p>}

      {/* Live Game State + Economy Advisor */}
      <div hidden={hidden.includes("stats") && hidden.includes("economy") && (hidden.includes("odds") || !rollOdds)} className="border-b border-slate-800/80 px-2.5 py-2">
        {!hidden.includes("stats") && <div className="grid grid-cols-4 gap-1.5 text-center">
          <StatPill label="VÒNG" value={roundLabel} accent="text-sky-300" />
          <StatPill label="CẤP" value={`${state.level ?? "--"}`} accent="text-indigo-300" />
          <StatPill label="VÀNG" value={`${state.gold ?? "--"}`} accent="text-amber-300" />
          <StatPill label="MÁU" value={`${state.hp ?? "--"}`} accent="text-emerald-300" />
        </div>}

        {!hidden.includes("economy") && <div className="mt-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-2 py-1.5">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[11px] font-bold text-amber-300">
              {economy.actionLabel}
            </span>
            {economy.nextInterestThreshold > 0 && <span className="text-[10px] text-slate-300">
              Mốc {economy.nextInterestThreshold}g
              {economy.goldToInterest > 0 ? ` (-${economy.goldToInterest})` : " (Max)"}
            </span>}
          </div>
          <p className="mt-0.5 text-[10px] leading-snug text-slate-200">
            {economy.reason}
          </p>
          <p className="mt-0.5 text-[10px] text-sky-300/90">{economy.tempoNote}</p>
        </div>}

        {/* Level Roll Odds */}
        {rollOdds && !hidden.includes("odds") && <div className="mt-1.5 flex items-center justify-between rounded bg-slate-900/75 px-2 py-1 text-[10px]">
          <span className="text-slate-400">Tỷ lệ Cấp {rollOdds.level}:</span>
          <div className="flex items-center gap-2 font-mono font-semibold">
            {rollOdds.odds.map((pct, i) => (
              <span key={i} className={ODDS_COLORS[i]}>
                {i + 1}v:{pct}%
              </span>
            ))}
          </div>
        </div>}
      </div>

      {/* 5-Slot Shop Highlights */}
      <div hidden={state.source === "live" && hidden.includes("shop") && hidden.includes("augments")} className="border-b border-slate-800/80 px-2.5 py-1.5">
        <div className="mb-1 flex items-center justify-between text-[10px] text-slate-400">
          <span>{hidden.includes("shop") ? "" : "CỬA HÀNG (OCR)"}</span>
          <div className="flex items-center gap-1">
            {state.source === "live" && !hidden.includes("augments") && (
              <button
                onClick={() =>
                  invoke<OverlaySnapshot>("scan_augments_now")
                    .then(setSnapshot)
                    .catch(() => {})
                }
                title="Quét 3 thẻ Lõi nâng cấp ở giữa màn hình ngay"
                className="rounded bg-fuchsia-500/20 px-1.5 py-0.5 text-[10px] text-fuchsia-300 hover:bg-fuchsia-500/30"
              >
                Quét Lõi
              </button>
            )}
            {state.source === "mock" && (
              <button
                onClick={stepMock}
                className="rounded bg-sky-500/20 px-1.5 py-0.5 text-[10px] text-sky-300 hover:bg-sky-500/30"
              >
                Đổi vòng Demo
              </button>
            )}
          </div>
        </div>
        {!hidden.includes("shop") && <div className="grid grid-cols-5 gap-1">
          {state.shop.map((slot) => {
            const label = slot.matchedChampion || slot.rawText || "--";
            const costClass = slot.cost
              ? costClassFor(slot.cost)
              : "border-slate-800 text-slate-500";
            return (
              <div
                key={slot.slot}
                title={slot.highlightReason ?? label}
                className={`flex flex-col items-center justify-center rounded border px-1 py-1 text-center ${
                  slot.shouldBuy
                    ? "border-emerald-400 bg-emerald-500/20 text-emerald-200 ring-1 ring-emerald-400/50"
                    : `bg-slate-900/75 ${costClass}`
                }`}
              >
                <span className="w-full truncate text-[10px] font-semibold">
                  {label}
                </span>
                <span className="text-[9px] opacity-80">
                  {slot.shouldBuy ? "MUA" : slot.cost ? `${slot.cost}v` : "-"}
                </span>
              </div>
            );
          })}
        </div>}

        {/* 3-Card Augment Recommendations */}
        {!hidden.includes("augments") && state.augments.length > 0 && (
          <div className="mt-1.5 border-t border-slate-800/70 pt-1.5">
            <div className="mb-1 flex items-center justify-between text-[10px] text-sky-300">
              <span>LÕI NÂNG CẤP (OCR + TFTACADEMY)</span>
            </div>
            <div className="grid grid-cols-3 gap-1">
              {state.augments.map((aug) => (
                <div
                  key={aug.slot}
                  title={aug.description || aug.rawText}
                  className={`rounded border px-1.5 py-1 text-left ${
                    aug.recommended
                      ? "border-emerald-400 bg-emerald-500/20 ring-1 ring-emerald-400/40"
                      : "border-slate-800 bg-slate-900/80"
                  }`}
                >
                  <div className="flex items-center justify-between gap-1">
                    <span className="truncate text-[10px] font-semibold text-slate-100">
                      {aug.matchedAugment || aug.rawText || "--"}
                    </span>
                    {aug.tier && (
                      <span
                        className={`shrink-0 rounded border px-1 text-[9px] font-bold ${
                          TIER_BADGE[aug.tier] ?? "border-slate-700 text-slate-300"
                        }`}
                      >
                        {aug.tier}
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 truncate text-[9px] text-slate-400">
                    {aug.recommended
                      ? "NÊN CHỌN"
                      : aug.reason || aug.rarity || "-"}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>

      {!collapsed && (
        <>
          {/* Navigation Tabs */}
          <div className="grid grid-cols-4 border-b border-slate-800/80 bg-slate-900/50 text-[11px] font-medium">
            <TabButton
              active={tab === "comps"}
              onClick={() => setTab("comps")}
              icon={<Swords size={12} />}
              label="Đội hình"
            />
            <TabButton active={tab === "board"} onClick={() => setTab("board")} icon={<Grid size={12} />} label="Bàn cờ" />
            <TabButton
              active={tab === "items"}
              onClick={() => setTab("items")}
              icon={<Sparkles size={12} />}
              label="Ghép đồ"
            />
            <TabButton
              active={tab === "calibrate"}
              onClick={() => setTab("calibrate")}
              icon={<SlidersHorizontal size={12} />}
              label="Tinh chỉnh"
            />
          </div>

          {/* Tab Body */}
          <div hidden={tab === "board"} className="min-h-0 flex-1 overflow-y-auto px-2.5 py-2 text-xs">
            {tab === "comps" && (
              <div className="space-y-2">
                {catalog && <PivotFinder key={catalog.setNumber} catalog={catalog} onPin={pinComp} />}
                {pinnedComp && (
                  <div className="rounded-lg border border-emerald-500/40 bg-emerald-950/35 p-2">
                    <div className="flex items-center justify-between gap-1">
                      <div className="flex items-center gap-1.5 min-w-0">
                        <span
                          className={`rounded border px-1 py-0.5 text-[10px] font-bold ${
                            TIER_BADGE[pinnedComp.tier] ??
                            "bg-slate-700 text-slate-200 border-slate-600"
                          }`}
                        >
                          {pinnedComp.tier}
                        </span>
                        <span className="truncate text-[12px] font-bold text-emerald-200">
                          {pinnedComp.title}
                        </span>
                      </div>
                      <div className="flex shrink-0 items-center gap-1">
                        {pinnedComp.teamPlannerCode && (
                          <button
                            onClick={() => copyTeamPlannerCode(pinnedComp)}
                            title={`Copy mã Team Planner dán vào TFT (${pinnedComp.teamPlannerCode})`}
                            className="flex items-center gap-0.5 rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-medium text-amber-200 hover:bg-amber-500/35"
                          >
                            {copiedCodeSlug === pinnedComp.slug ? (
                              <>
                                <Check size={10} className="text-emerald-300" />
                                <span>Đã copy mã</span>
                              </>
                            ) : (
                              <>
                                <KeyRound size={10} />
                                <span>Team Code</span>
                              </>
                            )}
                          </button>
                        )}
                        <button
                          onClick={() => setShowBoard((v) => !v)}
                          title="Ẩn/Hiện bàn cờ 7x4"
                          className={`rounded p-1 text-[10px] ${
                            showBoard
                              ? "bg-emerald-500/25 text-emerald-200"
                              : "bg-slate-800 text-slate-300"
                          }`}
                        >
                          <Grid size={11} />
                        </button>
                        <button
                          onClick={() => copyCompSummary(pinnedComp)}
                          title="Sao chép form đội hình"
                          className="rounded bg-slate-800/90 p-1 text-slate-300 hover:bg-sky-500/30 hover:text-sky-200"
                        >
                          {copiedSlug === pinnedComp.slug ? (
                            <Check size={11} className="text-emerald-300" />
                          ) : (
                            <Copy size={11} />
                          )}
                        </button>
                        <button
                          onClick={() => pinComp(null)}
                          className="flex items-center gap-0.5 rounded bg-slate-800/90 px-1.5 py-0.5 text-[10px] text-slate-300 hover:bg-rose-500/30 hover:text-rose-200"
                        >
                          <PinOff size={10} /> Bỏ
                        </button>
                      </div>
                    </div>
                    <div className="mt-0.5 flex flex-wrap items-center justify-between gap-1 text-[10px] text-slate-400">
                      <span>
                        {formatViStyle(pinnedComp.style)} • {pinnedComp.difficulty}
                      </span>
                      {pinnedComp.stats && (
                        <span className="rounded bg-slate-900/90 px-1.5 py-0.5 text-[9px] text-sky-300">
                          TB #{pinnedComp.stats.avgPlace.toFixed(2)} • Top4{" "}
                          {pinnedComp.stats.top4Rate.toFixed(1)}%
                        </span>
                      )}
                    </div>

                    {/* Active Trait Synergies */}
                    {pinnedTraitsSummary.length > 0 && (
                      <div className="mt-1.5 flex flex-wrap gap-1">
                        {pinnedTraitsSummary.map((tr) => (
                          <span
                            key={tr.name}
                            className={`rounded border px-1.5 py-0.5 text-[9px] font-semibold ${
                              tr.activeTierIdx >= 2
                                ? "border-amber-400/60 bg-amber-500/20 text-amber-200"
                                : tr.activeTierIdx >= 0
                                  ? "border-sky-400/50 bg-sky-500/15 text-sky-200"
                                  : "border-slate-800 bg-slate-900/70 text-slate-400"
                            }`}
                          >
                            {tr.count} {tr.name}
                          </span>
                        ))}
                      </div>
                    )}

                    {/* 7x4 Board Positioning Grid (CoachingTFT style) */}
                    {showBoard && (
                      <BoardMiniGrid units={pinnedComp.coreUnits} />
                    )}

                    {/* Early Form vs Carry Items */}
                    {pinnedComp.earlyUnits.length > 0 && (
                      <div className="mt-1.5 rounded bg-slate-900/75 px-1.5 py-1 text-[10px]">
                        <span className="font-semibold text-sky-300">
                          Form giữ máu:{" "}
                        </span>
                        <span className="text-slate-300">
                          {pinnedComp.earlyUnits.map((u) => u.name).join(" • ")}
                        </span>
                      </div>
                    )}

                    <div className="mt-1.5 flex flex-wrap gap-1">
                      {sortedCoreUnits.map((u, idx) => (
                        <div
                          key={`${u.apiName}-${idx}`}
                          title={u.items
                            .map((i) => {
                              const rec = itemRecipeMap.get(i.id);
                              return rec && rec.recipeNames.length === 2
                                ? `${i.name} (${rec.recipeNames.join(" + ")})`
                                : i.name;
                            })
                            .join(" | ")}
                          className={`rounded border bg-slate-900/85 px-1.5 py-0.5 text-[10px] ${costClassFor(
                            u.cost,
                          )}`}
                        >
                          <span className="font-semibold">
                            {u.items.length > 0 ? "★ " : ""}
                            {u.name}
                          </span>
                          {u.items.length > 0 && (
                            <span className="ml-1 text-[9px] text-amber-200/85">
                              ({u.items.map((i) => i.name).join(", ")})
                            </span>
                          )}
                        </div>
                      ))}
                    </div>

                    {pinnedComp.augments.length > 0 && (
                      <div className="mt-1.5 text-[10px] text-slate-300">
                        <span className="font-semibold text-sky-300">Lõi ưu tiên: </span>
                        {pinnedComp.augments.slice(0, 4).join(" • ")}
                      </div>
                    )}

                    {pinnedUnlocks.length > 0 && (
                      <div className="mt-1.5 space-y-0.5 rounded bg-amber-950/35 px-1.5 py-1 text-[9px] text-amber-200/90">
                        {pinnedUnlocks.map((un) => (
                          <div key={un.id}>
                            <span className="font-semibold">Mở khóa {un.name}: </span>
                            <span>{un.hint}</span>
                          </div>
                        ))}
                      </div>
                    )}

                    {pinnedComp.tips.length > 0 && (
                      <div className="mt-1.5 space-y-0.5 border-t border-emerald-500/20 pt-1 text-[10px] text-slate-300">
                        {pinnedComp.tips.slice(0, 2).map((t, idx) => (
                          <div key={idx}>
                            <span className="font-semibold text-amber-300">
                              {t.stage}:{" "}
                            </span>
                            <span>{t.tip}</span>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                )}

                {/* Auto-Suggested Comps based on Shop + Augments */}
                {!pinnedComp && suggestedComps.length > 0 && (
                  <div className="rounded-lg border border-sky-500/30 bg-sky-950/20 p-2">
                    <div className="mb-1 text-[10px] font-semibold text-sky-300">
                      ĐỀ XUẤT THEO SHOP / LÕI HIỆN TẠI
                    </div>
                    <div className="space-y-1">
                      {suggestedComps.map((sug) => (
                        <div
                          key={sug.slug}
                          className="flex items-center justify-between gap-1 rounded border border-slate-800 bg-slate-900/80 px-1.5 py-1"
                        >
                          <div className="min-w-0">
                            <div className="flex items-center gap-1">
                              <span
                                className={`rounded border px-1 text-[9px] font-bold ${
                                  TIER_BADGE[sug.tier] ??
                                  "border-slate-700 text-slate-300"
                                }`}
                              >
                                {sug.tier}
                              </span>
                              <span className="truncate text-[11px] font-semibold text-slate-100">
                                {sug.title}
                              </span>
                            </div>
                            <div className="truncate text-[9px] text-slate-400">
                              {sug.matchedUnits.length > 0
                                ? `Khớp shop: ${sug.matchedUnits.join(", ")}`
                                : formatViStyle(sug.style)}
                            </div>
                          </div>
                          <button
                            onClick={() => pinComp(sug.slug)}
                            className="shrink-0 rounded bg-sky-500/20 px-1.5 py-0.5 text-[10px] text-sky-200 hover:bg-sky-500/35"
                          >
                            Ghim
                          </button>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {/* Search & CoachingTFT-style Filters */}
                <div className="space-y-1.5">
                  <div className="relative">
                    <Search
                      size={12}
                      className="absolute left-2 top-2 text-slate-400"
                    />
                    <input
                      type="text"
                      value={compQuery}
                      onChange={(e) => setCompQuery(e.target.value)}
                      placeholder="Tìm đội hình, tướng, tộc hệ, lõi (vd: Pháp Sư, Ahri)..."
                      className="w-full rounded-md border border-slate-700/80 bg-slate-900/90 py-1 pl-6 pr-2 text-[11px] text-slate-100 placeholder-slate-500 focus:border-amber-400/60 focus:outline-none"
                    />
                  </div>
                  <div className="flex flex-wrap items-center gap-1 text-[9px]">
                    {(
                      [
                        ["ALL", "Tất cả"],
                        ["S", "Tier S"],
                        ["A", "Tier A"],
                        ["B", "Tier B"],
                        ["FAV", "Yêu thích"],
                      ] as const
                    ).map(([id, label]) => (
                      <button
                        key={id}
                        onClick={() => setTierFilter(id)}
                        className={`rounded border px-1.5 py-0.5 ${
                          tierFilter === id
                            ? "border-amber-400 bg-amber-500/20 text-amber-200"
                            : "border-slate-800 bg-slate-900 text-slate-400 hover:text-slate-200"
                        }`}
                      >
                        {label}
                      </button>
                    ))}
                    <span className="mx-0.5 text-slate-700">|</span>
                    {(
                      [
                        ["ALL", "Mọi bài"],
                        ["FAST8", "Fast 8"],
                        ["FAST9", "Fast 9"],
                        ["REROLL", "Reroll"],
                      ] as const
                    ).map(([id, label]) => (
                      <button
                        key={id}
                        onClick={() => setStyleFilter(id)}
                        className={`rounded border px-1.5 py-0.5 ${
                          styleFilter === id
                            ? "border-sky-400 bg-sky-500/20 text-sky-200"
                            : "border-slate-800 bg-slate-900 text-slate-400 hover:text-slate-200"
                        }`}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="space-y-1.5">
                  {filteredComps.map((comp) => {
                    const isPinned = pinnedComp?.slug === comp.slug;
                    const isFav = favorites.has(comp.slug);
                    return (
                      <div
                        key={comp.slug}
                        className={`rounded-md border p-1.5 transition-colors ${
                          isPinned
                            ? "border-emerald-500/60 bg-emerald-950/25"
                            : "border-slate-800 bg-slate-900/70 hover:border-slate-600"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-1">
                          <div className="flex items-center gap-1.5 min-w-0">
                            <span
                              className={`rounded border px-1 py-0.5 text-[9px] font-bold ${
                                TIER_BADGE[comp.tier] ??
                                "bg-slate-800 text-slate-300 border-slate-700"
                              }`}
                            >
                              {comp.tier}
                            </span>
                            <span className="truncate text-[11px] font-semibold text-slate-100">
                              {comp.title}
                            </span>
                          </div>
                          <div className="flex shrink-0 items-center gap-1">
                            <button
                              onClick={() => toggleFavorite(comp.slug)}
                              title="Yêu thích"
                              className={`rounded p-1 ${
                                isFav
                                  ? "text-rose-400"
                                  : "text-slate-500 hover:text-slate-300"
                              }`}
                            >
                              <Heart
                                size={10}
                                fill={isFav ? "currentColor" : "none"}
                              />
                            </button>
                            <button
                              onClick={() => pinComp(isPinned ? null : comp.slug)}
                              className={`flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px] ${
                                isPinned
                                  ? "bg-emerald-500/25 text-emerald-300"
                                  : "bg-slate-800 text-slate-300 hover:bg-amber-500/25 hover:text-amber-200"
                              }`}
                            >
                              <Pin size={10} />
                              {isPinned ? "Đang ghim" : "Ghim"}
                            </button>
                          </div>
                        </div>
                        <div className="mt-1 flex items-center justify-between gap-2 text-[10px] text-slate-400">
                          <span className="truncate">
                            {comp.coreUnits.map((u) => u.name).join(" • ")}
                          </span>
                          <span className="shrink-0 text-[9px] text-sky-300/80">
                            {comp.stats
                              ? `Top4 ${comp.stats.top4Rate.toFixed(0)}%`
                              : comp.style}
                          </span>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {tab === "items" && (
              <div className="space-y-2">
                {/* Interactive Component Bag Calculator */}
                <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-semibold text-amber-300">
                      MẢNH ĐỒ ĐANG CÓ ({bagComponents.length}/10)
                    </span>
                    {bagComponents.length > 0 && (
                      <button
                        onClick={() => setBagComponents([])}
                        className="flex items-center gap-0.5 rounded bg-slate-800 px-1.5 py-0.5 text-[9px] text-slate-300 hover:text-rose-300"
                      >
                        <Trash2 size={9} /> Xóa hết
                      </button>
                    )}
                  </div>

                  <div className="mt-1.5 flex flex-wrap gap-1">
                    {(catalog?.componentItems ?? []).map((comp) => (
                      <button
                        key={comp.id}
                        onClick={() => addComponentToBag(comp.id)}
                        className="flex items-center gap-0.5 rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 text-[9px] text-slate-200 hover:border-amber-400/60"
                      >
                        <Plus size={9} className="text-amber-300" />
                        {comp.name}
                      </button>
                    ))}
                  </div>

                  {bagComponents.length > 0 && (
                    <div className="mt-1.5 flex flex-wrap gap-1 border-t border-slate-800 pt-1.5">
                      {bagComponents.map((id, idx) => {
                        const nm =
                          catalog?.componentItems.find((c) => c.id === id)
                            ?.name ?? id;
                        return (
                          <button
                            key={`${id}-${idx}`}
                            onClick={() => removeBagIndex(idx)}
                            title="Bấm để bỏ mảnh này"
                            className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[9px] text-amber-200 hover:bg-rose-500/25"
                          >
                            {nm} ×
                          </button>
                        );
                      })}
                    </div>
                  )}

                  {craftableItems.length > 0 && (
                    <div className="mt-2 space-y-1 border-t border-slate-800 pt-1.5">
                      <div className="text-[10px] font-semibold text-emerald-300">
                        GHÉP ĐƯỢC NGAY ({craftableItems.length} món):
                      </div>
                      {craftableItems.map((it) => {
                        const isBis = pinnedBisItemIds.has(it.id);
                        return (
                          <div
                            key={it.id}
                            className={`flex items-center justify-between rounded border px-1.5 py-0.5 text-[10px] ${
                              isBis
                                ? "border-emerald-400/60 bg-emerald-500/15 text-emerald-200"
                                : "border-slate-800 bg-slate-950/70 text-slate-200"
                            }`}
                          >
                            <span className="font-semibold">
                              {isBis ? "[Chuẩn bài] " : ""}
                              {it.name}
                            </span>
                            <span className="text-[9px] text-amber-300/90">
                              {it.recipeNames.join(" + ")}
                            </span>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>

                <div className="relative">
                  <Search
                    size={12}
                    className="absolute left-2 top-2 text-slate-400"
                  />
                  <input
                    type="text"
                    value={itemQuery}
                    onChange={(e) => setItemQuery(e.target.value)}
                    placeholder="Tra công thức đồ (vd: Cuồng Đao, Cung Gỗ)..."
                    className="w-full rounded-md border border-slate-700/80 bg-slate-900/90 py-1 pl-6 pr-2 text-[11px] text-slate-100 placeholder-slate-500 focus:border-amber-400/60 focus:outline-none"
                  />
                </div>
                <div className="space-y-1">
                  {filteredItems.map((it) => (
                    <div
                      key={it.id}
                      className="flex items-center justify-between gap-2 rounded border border-slate-800 bg-slate-900/75 px-2 py-1"
                    >
                      <span className="text-[11px] font-semibold text-slate-100">
                        {it.name}
                      </span>
                      <span className="text-[10px] text-amber-300/90">
                        {it.recipeNames.join(" + ")}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {tab === "calibrate" && (
              <div className="space-y-2.5">
                <fieldset className="rounded-lg border border-slate-700 px-2 py-1.5 text-[11px] text-slate-200">
                  <legend className="px-1">Hiển thị trên HUD</legend>
                  <div className="grid grid-cols-2 gap-1.5">
                    {(Object.keys(WIDGET_LABELS) as Widget[]).map(widget => <label key={widget} className="flex items-center gap-1.5">
                      <input type="checkbox" checked={!hidden.includes(widget)} onChange={() => toggleWidget(widget)} />
                      {WIDGET_LABELS[widget]}
                    </label>)}
                  </div>
                </fieldset>
                <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-2">
                  <div className="flex items-center justify-between">
                    <span className="flex items-center gap-1 text-[11px] font-semibold text-slate-200">
                      <Crosshair size={12} className="text-sky-400" />
                      Căn chỉnh vùng OCR (16:9 chuẩn hóa)
                    </span>
                    <button
                      onClick={resetCal}
                      className="rounded bg-slate-800 px-1.5 py-0.5 text-[10px] text-slate-300 hover:bg-slate-700"
                    >
                      Mặc định
                    </button>
                  </div>

                  <div className="mt-2 grid grid-cols-2 gap-2 text-[10px]">
                    <CalSlider
                      label={`Dịch ngang X (${(calibration.offsetX * 100).toFixed(1)}%)`}
                      value={calibration.offsetX}
                      min={-0.08}
                      max={0.08}
                      step={0.002}
                      onChange={(v) => updateCal({ ...calibration, offsetX: v })}
                    />
                    <CalSlider
                      label={`Dịch dọc Y (${(calibration.offsetY * 100).toFixed(1)}%)`}
                      value={calibration.offsetY}
                      min={-0.08}
                      max={0.08}
                      step={0.002}
                      onChange={(v) => updateCal({ ...calibration, offsetY: v })}
                    />
                    <CalSlider
                      label={`Co giãn X (${calibration.scaleX.toFixed(2)}x)`}
                      value={calibration.scaleX}
                      min={0.85}
                      max={1.15}
                      step={0.01}
                      onChange={(v) => updateCal({ ...calibration, scaleX: v })}
                    />
                    <CalSlider
                      label={`Co giãn Y (${calibration.scaleY.toFixed(2)}x)`}
                      value={calibration.scaleY}
                      min={0.85}
                      max={1.15}
                      step={0.01}
                      onChange={(v) => updateCal({ ...calibration, scaleY: v })}
                    />
                  </div>

                  <div className="mt-2">
                    <div className="mb-1 flex items-center justify-between text-[10px] text-slate-400">
                      <span>Bản đồ khung chụp trên màn hình TFT:</span>
                      <span>
                        {state.windowSize
                          ? `${state.windowSize[0]}×${state.windowSize[1]}`
                          : "1920×1080"}
                      </span>
                    </div>
                    <div className="relative aspect-video w-full overflow-hidden rounded border border-slate-700 bg-slate-950">
                      {[
                        { r: calibration.stage, label: "Vòng", color: "border-sky-400 bg-sky-400/20" },
                        { r: calibration.gold, label: "Vàng", color: "border-amber-400 bg-amber-400/20" },
                        { r: calibration.level, label: "Cấp", color: "border-indigo-400 bg-indigo-400/20" },
                        ...calibration.augmentSlots.map((r, i) => ({
                          r,
                          label: `L${i + 1}`,
                          color: "border-fuchsia-400 bg-fuchsia-400/20",
                        })),
                        ...calibration.shopSlots.map((r, i) => ({
                          r,
                          label: `S${i + 1}`,
                          color: "border-emerald-400 bg-emerald-400/20",
                        })),
                      ].map((box, idx) => {
                        const x =
                          (0.5 +
                            (box.r.x - 0.5) * calibration.scaleX +
                            calibration.offsetX) *
                          100;
                        const y =
                          (0.5 +
                            (box.r.y - 0.5) * calibration.scaleY +
                            calibration.offsetY) *
                          100;
                        const w = box.r.w * calibration.scaleX * 100;
                        const h = box.r.h * calibration.scaleY * 100;
                        return (
                          <div
                            key={idx}
                            style={{
                              left: `${x}%`,
                              top: `${y}%`,
                              width: `${w}%`,
                              height: `${h}%`,
                            }}
                            className={`absolute flex items-center justify-center border text-[7px] font-bold text-white ${box.color}`}
                          >
                            {box.label}
                          </div>
                        );
                      })}
                    </div>
                  </div>
                </div>

                {/* Live OCR Diagnostic tool */}
                <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-2 text-[10px]">
                  <div className="flex items-center justify-between">
                    <span className="flex items-center gap-1 font-semibold text-slate-200">
                      <Activity size={11} className="text-emerald-400" />
                      Kiểm tra OCR trực tiếp
                    </span>
                    <button
                      onClick={runOcrDiagnostic}
                      className="rounded bg-emerald-500/20 px-2 py-0.5 text-emerald-300 hover:bg-emerald-500/30"
                    >
                      Chụp & đọc thử
                    </button>
                  </div>
                  {diag && (
                    <div className="mt-1.5 space-y-0.5 rounded bg-slate-950 p-1.5 text-[10px] text-slate-300">
                      <div className="text-amber-300">{diag.message}</div>
                      {diag.windowFound && (
                        <>
                          <div>
                            Vòng: {diag.stageText} • Vàng: {diag.goldText} • Cấp:{" "}
                            {diag.levelText} ({diag.latencyMs}ms)
                          </div>
                          <div>Shop raw: {diag.shopTexts.join(" | ")}</div>
                          <div>Lõi raw: {diag.augmentTexts.join(" | ")}</div>
                        </>
                      )}
                    </div>
                  )}
                </div>

                {/* Dataset Sync & Shortcuts info */}
                <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-2 text-[10px] text-slate-300">
                  <div className="flex items-center justify-between">
                    <span className="flex items-center gap-1 font-semibold">
                      <Wrench size={11} className="text-amber-300" />
                      Set {catalog?.setNumber ?? 19} • Dữ liệu Riot{" "}
                      {catalog?.patch ?? "--"}
                    </span>
                    <button
                      onClick={handleSync}
                      disabled={syncing}
                      className="flex items-center gap-1 rounded bg-sky-500/20 px-2 py-0.5 text-sky-300 hover:bg-sky-500/30 disabled:opacity-50"
                    >
                      <RefreshCw
                        size={10}
                        className={syncing ? "animate-spin" : ""}
                      />
                      {syncing ? "Đang tải..." : "Sync Patch"}
                    </button>
                  </div>
                  <div className="mt-1.5 space-y-0.5 text-slate-400">
                    <div>Phím tắt: F9 = Bật/Tắt xuyên chuột</div>
                    <div>Phím tắt: Ctrl+Shift+T = Ẩn/Hiện Overlay</div>
                    <div>Lưu ý: Để TFT ở chế độ Borderless hoặc Windowed</div>
                  </div>
                </div>
              </div>
            )}
          </div>
        </>
      )}
      {catalog && <div hidden={collapsed || tab !== "board"} className="min-h-0 flex-1 overflow-y-auto px-2.5 py-2 text-xs">
        <BoardBuilder key={catalog.setNumber} catalog={catalog} costClass={costBgFor} />
      </div>}
    </div>
  );
}

function BoardMiniGrid({ units }: { units: CompUnit[] }) {
  const bySlot = new Map<number, CompUnit>();
  for (const u of units) {
    if (u.boardIndex !== null && u.boardIndex >= 0 && u.boardIndex < 28) {
      bySlot.set(u.boardIndex, u);
    }
  }

  return (
    <div className="mt-1.5 rounded border border-emerald-500/25 bg-slate-950/85 p-1.5">
      <div className="mb-1 flex items-center justify-between text-[9px] text-slate-400">
        <span>VỊ TRÍ BÀN CỜ (Hàng trên = Tuyến đầu)</span>
        <span>★ = Chủ lực</span>
      </div>
      <div className="space-y-1">
        {[0, 1, 2, 3].map((row) => (
          <div
            key={row}
            className={`grid grid-cols-7 gap-0.5 ${row % 2 === 1 ? "pl-2.5" : "pr-2.5"}`}
          >
            {[0, 1, 2, 3, 4, 5, 6].map((col) => {
              const idx = row * 7 + col;
              const u = bySlot.get(idx);
              if (!u) {
                return (
                  <div
                    key={col}
                    className="h-5 rounded border border-slate-800/80 bg-slate-900/50"
                  />
                );
              }
              return (
                <div
                  key={col}
                  title={`${u.name}${
                    u.items.length > 0
                      ? ` (${u.items.map((i) => i.name).join(", ")})`
                      : ""
                  }`}
                  className={`flex h-5 items-center justify-center rounded border px-0.5 text-[8px] font-bold ${costBgFor(
                    u.cost,
                  )}`}
                >
                  <span className="truncate">
                    {u.items.length > 0 ? "★" : ""}
                    {u.name}
                  </span>
                </div>
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
}

function StatPill({
  label,
  value,
  accent,
}: {
  label: string;
  value: string;
  accent: string;
}) {
  return (
    <div className="rounded border border-slate-800 bg-slate-900/80 px-1.5 py-1">
      <div className="text-[9px] text-slate-400">{label}</div>
      <div className={`text-xs font-bold ${accent}`}>{value}</div>
    </div>
  );
}

function TabButton({
  active,
  onClick,
  icon,
  label,
}: {
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  label: string;
}) {
  return (
    <button
      onClick={onClick}
      className={`flex items-center justify-center gap-1 border-b-2 py-1.5 transition-colors ${
        active
          ? "border-amber-400 bg-slate-800/60 text-amber-300"
          : "border-transparent text-slate-400 hover:text-slate-200"
      }`}
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}

function CalSlider({
  label,
  value,
  min,
  max,
  step,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (val: number) => void;
}) {
  return (
    <label className="flex flex-col gap-0.5 text-slate-300">
      <span>{label}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(parseFloat(e.target.value))}
        className="h-1.5 w-full accent-amber-400"
      />
    </label>
  );
}
