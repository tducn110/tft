import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Grid, SlidersHorizontal, Sparkles, Swords } from "lucide-react";
import BoardBuilder from "../BoardBuilder";
import { costTileClass } from "../components/ui/AssetIcon";
import CalibrateTab, { WIDGET_LABELS, type WidgetKey } from "../features/calibrate/CalibrateTab";
import {
  buildAugmentByName,
  buildChampionByApi,
  buildItemById,
  buildTraitByName,
  canCraftFromBag,
  extractPinnedUnlocks,
  filterMetaComps,
  summarizePinnedTraits,
} from "../features/comps/catalogSelectors";
import CompsTab, { formatViStyle, type StyleFilter, type TierFilter } from "../features/comps/CompsTab";
import LiveHudStrip from "../features/hud/LiveHudStrip";
import ItemsTab from "../features/items/ItemsTab";
import type {
  CatalogSummary,
  DataSourceMode,
  HudCalibration,
  MetaComp,
  OcrDiagnostic,
  OverlaySnapshot,
} from "../types";

type TabId = "comps" | "board" | "items" | "calibrate";
const FAVORITES_KEY = "tft_overlay_favorite_comps_v1";
const WIDGETS_KEY = "tft_overlay_widgets_v1";

function hiddenWidgets(): WidgetKey[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(WIDGETS_KEY) ?? "[]");
    return Array.isArray(v)
      ? v.filter((k): k is WidgetKey => typeof k === "string" && Object.prototype.hasOwnProperty.call(WIDGET_LABELS, k))
      : [];
  } catch {
    return [];
  }
}

function loadFavorites(): Set<string> {
  try {
    const arr = JSON.parse(localStorage.getItem(FAVORITES_KEY) ?? "[]");
    return Array.isArray(arr) ? new Set(arr) : new Set();
  } catch {
    return new Set();
  }
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export default function DockApp() {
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
  const [hidden, setHidden] = useState<WidgetKey[]>(hiddenWidgets);

  useEffect(() => {
    if (!isTauriRuntime()) return;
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
        unlisten = await listen<OverlaySnapshot>("overlay:snapshot", (ev) => setSnapshot(ev.payload));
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

  const championByApi = useMemo(() => buildChampionByApi(catalog), [catalog]);
  const traitByName = useMemo(() => buildTraitByName(catalog), [catalog]);
  const augmentByName = useMemo(() => buildAugmentByName(catalog), [catalog]);
  const itemById = useMemo(() => buildItemById(catalog), [catalog]);
  const filteredComps = useMemo(
    () => filterMetaComps(catalog, compQuery, tierFilter, styleFilter, favorites, championByApi),
    [catalog, compQuery, tierFilter, styleFilter, favorites, championByApi],
  );
  const bagCounts = useMemo(() => {
    const m = new Map<string, number>();
    for (const id of bagComponents) m.set(id, (m.get(id) ?? 0) + 1);
    return m;
  }, [bagComponents]);
  const pinnedBisItemIds = useMemo(() => {
    const s = new Set<string>();
    for (const u of snapshot?.pinnedComp?.coreUnits ?? []) for (const it of u.items) s.add(it.id);
    return s;
  }, [snapshot?.pinnedComp]);
  const craftableItems = useMemo(() => {
    if (!catalog || bagComponents.length < 2) return [];
    return catalog.items
      .filter((it) => canCraftFromBag(it.recipe, bagCounts))
      .sort((a, b) => Number(pinnedBisItemIds.has(b.id)) - Number(pinnedBisItemIds.has(a.id)) || a.name.localeCompare(b.name));
  }, [catalog, bagComponents.length, bagCounts, pinnedBisItemIds]);
  const filteredItems = useMemo(() => {
    if (!catalog) return [];
    const q = itemQuery.trim().toLowerCase();
    return q
      ? catalog.items.filter((it) => it.name.toLowerCase().includes(q) || it.recipeNames.some((r) => r.toLowerCase().includes(q)))
      : catalog.items;
  }, [catalog, itemQuery]);

  const pinnedComp = snapshot?.pinnedComp;
  const pinnedTraits = useMemo(() => summarizePinnedTraits(pinnedComp, championByApi, traitByName), [pinnedComp, championByApi, traitByName]);
  const pinnedUnlocks = useMemo(() => extractPinnedUnlocks(pinnedComp, championByApi), [pinnedComp, championByApi]);

  function toggleWidget(widget: WidgetKey) {
    const next = hidden.includes(widget) ? hidden.filter((k) => k !== widget) : [...hidden, widget];
    try {
      localStorage.setItem(WIDGETS_KEY, JSON.stringify(next));
      setHidden(next);
    } catch {
      setStatusMsg("Không lưu được cài đặt hiển thị");
    }
  }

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
    const text = [
      `[${comp.tier}] ${comp.title} - ${formatViStyle(comp.style)}`,
      `Đội hình: ${comp.coreUnits.map((u) => u.name).join(", ")}`,
      carries.length ? `Đồ chuẩn: ${carries.join(" | ")}` : "",
      comp.augments.length ? `Lõi: ${comp.augments.slice(0, 4).join(", ")}` : "",
    ].filter(Boolean).join("\n");
    try {
      await navigator.clipboard.writeText(text);
      setCopiedSlug(comp.slug);
      setTimeout(() => setCopiedSlug(null), 1600);
    } catch {
      // clipboard unavailable
    }
  }

  async function copyTeamPlannerCode(comp: MetaComp) {
    if (!comp.teamPlannerCode) return;
    try {
      await navigator.clipboard.writeText(comp.teamPlannerCode);
      setCopiedCodeSlug(comp.slug);
      setTimeout(() => setCopiedCodeSlug(null), 1800);
    } catch {
      // clipboard unavailable
    }
  }

  async function pinComp(slug: string | null) {
    try {
      setSnapshot(await invoke<OverlaySnapshot>("pin_comp", { slug }));
    } catch (err) {
      setStatusMsg(`Không ghim được bài: ${String(err)}`);
    }
  }

  async function updateCal(next: HudCalibration) {
    try {
      setSnapshot(await invoke<OverlaySnapshot>("update_calibration", { cal: next }));
    } catch (err) {
      setStatusMsg(`Không lưu được tinh chỉnh: ${String(err)}`);
    }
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

  if (!snapshot) {
    return (
      <div className="hex-shell m-1 rounded-xl p-3 text-xs text-slate-200 backdrop-blur-md">
        <div className="font-bold tracking-wide text-amber-300">TFT Overlay VN</div>
        <p className="mt-1 text-slate-400">
          {isTauriRuntime()
            ? "Đang khởi động Live Client API, Spatial HUD & PaddleOCR..."
            : "Đang mở ở chế độ trình duyệt (chạy qua Tauri để kích hoạt đầy đủ 2 cửa sổ Spatial HUD)."}
        </p>
        {statusMsg && <p className="mt-1 text-rose-400">{statusMsg}</p>}
      </div>
    );
  }

  const { state, economy, rollOdds, suggestedComps, calibration, clickThrough, debugBoxes, boardGuide = true } = snapshot;

  return (
    <div className={`hex-shell flex h-full w-full flex-col rounded-xl transition-opacity backdrop-blur-md ${clickThrough ? "opacity-80" : "opacity-100"}`}>
      <LiveHudStrip
        state={state}
        economy={economy}
        rollOdds={rollOdds}
        clickThrough={clickThrough}
        debugBoxes={debugBoxes}
        boardGuide={boardGuide}
        collapsed={collapsed}
        statusMsg={statusMsg}
        hidden={hidden}
        championByApi={championByApi}
        augmentByName={augmentByName}
        traitByName={traitByName}
        onToggleBoardGuide={() => invoke("set_board_guide", { enabled: !boardGuide }).catch(() => {})}
        onToggleDebugBoxes={() => invoke("set_debug_boxes", { enabled: !debugBoxes }).catch((err) => setStatusMsg(`Không bật được khung: ${String(err)}`))}
        onToggleSourceMode={() => {
          const next: DataSourceMode = state.source === "live" ? "mock" : "live";
          invoke<OverlaySnapshot>("set_source_mode", { mode: next }).then(setSnapshot).catch(() => {});
        }}
        onToggleClickThrough={() => invoke("set_click_through", { enabled: !clickThrough }).catch((err) => setStatusMsg(`Không đổi được xuyên chuột: ${String(err)}`))}
        onToggleCollapsed={async () => {
          const next = !collapsed;
          try {
            if (isTauriRuntime()) await invoke("set_overlay_collapsed", { collapsed: next });
            setCollapsed(next);
          } catch (err) {
            setStatusMsg(`Không đổi được kích thước: ${String(err)}`);
          }
        }}
        onHideOverlay={() => invoke("hide_overlay").catch(() => {})}
        onScanAugments={() => invoke<OverlaySnapshot>("scan_augments_now").then(setSnapshot).catch(() => {})}
        onStepMock={() => invoke<OverlaySnapshot>("step_mock_scenario").then(setSnapshot).catch(() => {})}
      />

      {!collapsed && (
        <>
          <div className="grid grid-cols-4 border-b border-slate-800/85 bg-slate-950/70 text-[11px] font-bold">
            <TabButton active={tab === "comps"} onClick={() => setTab("comps")} icon={<Swords size={12} />} label="Đội hình" />
            <TabButton active={tab === "board"} onClick={() => setTab("board")} icon={<Grid size={12} />} label="Bàn cờ" />
            <TabButton active={tab === "items"} onClick={() => setTab("items")} icon={<Sparkles size={12} />} label="Ghép đồ" />
            <TabButton active={tab === "calibrate"} onClick={() => setTab("calibrate")} icon={<SlidersHorizontal size={12} />} label="Tinh chỉnh" />
          </div>

          <div hidden={tab === "board"} className="min-h-0 flex-1 overflow-y-auto px-2.5 py-2 text-xs">
            {tab === "comps" && (
              <CompsTab
                catalog={catalog}
                pinnedComp={pinnedComp}
                pinnedTraits={pinnedTraits}
                pinnedUnlocks={pinnedUnlocks}
                suggestedComps={suggestedComps}
                filteredComps={filteredComps}
                championByApi={championByApi}
                itemById={itemById}
                augmentByName={augmentByName}
                traitByName={traitByName}
                favorites={favorites}
                showBoard={showBoard}
                compQuery={compQuery}
                tierFilter={tierFilter}
                styleFilter={styleFilter}
                copiedSlug={copiedSlug}
                copiedCodeSlug={copiedCodeSlug}
                onToggleBoard={() => setShowBoard((v) => !v)}
                onQueryChange={setCompQuery}
                onTierChange={setTierFilter}
                onStyleChange={setStyleFilter}
                onToggleFavorite={toggleFavorite}
                onPin={pinComp}
                onCopySummary={copyCompSummary}
                onCopyTeamCode={copyTeamPlannerCode}
              />
            )}
            {tab === "items" && (
              <ItemsTab
                componentItems={catalog?.componentItems ?? []}
                bagComponents={bagComponents}
                craftableItems={craftableItems}
                filteredItems={filteredItems}
                pinnedBisItemIds={pinnedBisItemIds}
                itemById={itemById}
                itemQuery={itemQuery}
                onAddComponent={(id) => bagComponents.length < 10 && setBagComponents((prev) => [...prev, id])}
                onRemoveBagIndex={(idx) => setBagComponents((prev) => prev.filter((_, i) => i !== idx))}
                onClearBag={() => setBagComponents([])}
                onQueryChange={setItemQuery}
              />
            )}
            {tab === "calibrate" && (
              <CalibrateTab
                calibration={calibration}
                windowSize={state.windowSize}
                debugBoxes={debugBoxes}
                hidden={hidden}
                diag={diag}
                syncing={syncing}
                setNumber={catalog?.setNumber ?? 19}
                patch={catalog?.patch ?? "--"}
                onToggleWidget={toggleWidget}
                onToggleDebugBoxes={() => invoke("set_debug_boxes", { enabled: !debugBoxes }).catch(() => {})}
                onUpdateCal={updateCal}
                onResetCal={() => invoke<OverlaySnapshot>("reset_calibration").then(setSnapshot).catch((err) => setStatusMsg(`Không đặt lại được tinh chỉnh: ${String(err)}`))}
                onRunDiagnostic={() => invoke<OcrDiagnostic>("diagnose_ocr").then(setDiag).catch((err) => setStatusMsg(`Không kiểm tra được OCR: ${String(err)}`))}
                onSaveSample={() => invoke<string>("save_diagnostic_capture").then((p) => setStatusMsg(`Đã lưu ảnh mẫu: ${p}`)).catch((err) => setStatusMsg(`${String(err)}`))}
                onSync={handleSync}
              />
            )}
          </div>
        </>
      )}

      {catalog && (
        <div hidden={collapsed || tab !== "board"} className="min-h-0 flex-1 overflow-y-auto px-2.5 py-2 text-xs">
          <BoardBuilder key={catalog.setNumber} catalog={catalog} costClass={costTileClass} />
        </div>
      )}
    </div>
  );
}

function TabButton({ active, onClick, icon, label }: { active: boolean; onClick: () => void; icon: React.ReactNode; label: string }) {
  return (
    <button
      onClick={onClick}
      className={`flex items-center justify-center gap-1 border-b-2 py-2 transition-colors ${
        active ? "border-amber-400 bg-amber-500/15 text-amber-200" : "border-transparent text-slate-400 hover:text-slate-200"
      }`}
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}
