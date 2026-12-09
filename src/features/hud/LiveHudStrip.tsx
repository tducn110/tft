import { useEffect, useState, type FormEvent, type KeyboardEvent } from "react";
import {
  BookOpen, ChevronDown, ChevronUp, EyeOff, GripVertical, Hexagon,
  Lock, Radio, RefreshCw, ScanSearch, ShieldCheck, Unlock, User, X,
} from "lucide-react";
import { AugmentCard, DataStatusBadge, ErrorState, MetricTile, ShopSlotCard } from "../../components/ui/ControlPrimitives";
import { formatPlayerRank, PLAYER_SOURCE_LABEL, type NormalizedGameState } from "../../lib/dataState";
import type { AugmentInfo, OverlaySnapshot } from "../../types";

export type AppContext = "live" | "library";

const CONTEXT_TABS: { id: AppContext; label: string; icon: typeof Radio }[] = [
  { id: "live", label: "LIVE OVERLAY", icon: Radio },
  { id: "library", label: "COMP LIBRARY", icon: BookOpen },
];
const REGIONS = ["vn2", "sg2", "tw2", "kr", "jp1", "na1", "euw1", "oc1"] as const;

export interface LiveHudStripProps {
  snapshot: OverlaySnapshot;
  normalized: NormalizedGameState;
  context: AppContext;
  onContextChange: (ctx: AppContext) => void;
  collapsed: boolean;
  riotPanelOpen: boolean;
  onToggleRiotPanel: () => void;
  riotSyncing: boolean;
  onSaveAndSyncRiot: (riotId: string, region: string, apiKey: string) => void;
  onSyncRiot: () => void;
  onClearApiKey?: () => void;
  statusMsg: string | null;
  statusIsError?: boolean;
  onDismissStatus?: () => void;
  onToggleDebugBoxes?: () => void;
  onToggleBoardGuide: () => void;
  onToggleClickThrough: () => void;
  onToggleCollapsed: () => void;
  onHideOverlay: () => void;
}

export interface LiveTelemetryPanelProps {
  snapshot: OverlaySnapshot;
  normalized: NormalizedGameState;
  augmentByName: Map<string, AugmentInfo>;
  onScanAugments: () => void;
}

export default function LiveHudStrip({
  snapshot, normalized, context, onContextChange, collapsed,
  riotPanelOpen, onToggleRiotPanel, riotSyncing, onSaveAndSyncRiot, onSyncRiot, onClearApiKey,
  statusMsg, statusIsError = false, onDismissStatus,
  onToggleDebugBoxes, onToggleBoardGuide, onToggleClickThrough, onToggleCollapsed, onHideOverlay,
}: LiveHudStripProps) {
  const { economy, clickThrough, debugBoxes = false, boardGuide = true, pinnedComp } = snapshot;
  const player = normalized.player;
  const rankText = formatPlayerRank(player);
  const sourceTag = PLAYER_SOURCE_LABEL[player.source];
  const apiAccessLabel =
    player.apiAccessMode === "proxy"
      ? "Riot Proxy sẵn sàng"
      : player.apiAccessMode === "personal_key"
        ? "API Key cá nhân"
        : player.apiKeyConfigured
          ? "Riot API đã sẵn sàng"
          : "Chưa cấu hình Riot API";

  const [draftRiotId, setDraftRiotId] = useState(player.riotId);
  const [draftRegion, setDraftRegion] = useState(player.region || "vn2");
  const [draftApiKey, setDraftApiKey] = useState("");

  useEffect(() => {
    setDraftRiotId(player.riotId);
    setDraftRegion(player.region || "vn2");
  }, [player.riotId, player.region]);

  const iconBtn = (active: boolean) =>
    `inline-flex h-7 w-7 items-center justify-center rounded-[4px] border text-[11px] transition-colors ${
      active ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#5A555C] bg-[#29262A] text-[#DEDADD] hover:border-white hover:text-white"
    }`;

  function handleContextKey(e: KeyboardEvent<HTMLButtonElement>, idx: number) {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    e.preventDefault();
    onContextChange(CONTEXT_TABS[(idx + (e.key === "ArrowRight" ? 1 : -1) + CONTEXT_TABS.length) % CONTEXT_TABS.length].id);
  }

  function handleRiotSubmit(e: FormEvent) {
    e.preventDefault();
    onSaveAndSyncRiot(draftRiotId.trim(), draftRegion, draftApiKey);
    setDraftApiKey("");
  }

  return (
    <header className="shrink-0">
      {/* Row 1: Window Bar — drag region strictly isolated from interactive controls */}
      <div className="ctrl-header flex items-center justify-between gap-2 rounded-t-[5px] px-2.5 py-1.5">
        <div
          data-tauri-drag-region={!clickThrough ? true : undefined}
          className={`flex min-w-0 flex-1 items-center gap-2 py-0.5 ${clickThrough ? "" : "cursor-move select-none"}`}
        >
          <GripVertical size={14} aria-hidden="true" className="shrink-0 text-[#DEDADD]/70" />
          <span className="truncate text-[12px] font-bold tracking-[0.06em] text-white">TFT OVERLAY</span>
          <DataStatusBadge status={normalized.globalStatus} label={normalized.sourceLabel} title={normalized.sourceDetail} compact />
          {collapsed && (
            <span className="ctrl-num hidden truncate text-[11px] font-semibold text-[#DEDADD] sm:inline">
              Vòng {normalized.round.display} · {normalized.gold.display}g · {normalized.hp.display} HP · {economy.actionLabel}
            </span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1" role="toolbar" aria-label="Điều khiển cửa sổ">
          <button
            type="button"
            onClick={onToggleRiotPanel}
            aria-expanded={riotPanelOpen}
            aria-label={`Tài khoản Riot ${player.riotId} (${player.region.toUpperCase()}) — cấu hình và đồng bộ Riot API`}
            title="Cấu hình Riot ID & Đồng bộ Riot Games API"
            className={`inline-flex h-7 max-w-[215px] items-center gap-1.5 rounded-[4px] border px-2 text-[11px] font-semibold transition-colors ${
              riotPanelOpen ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#5A555C] bg-[#29262A] text-white hover:border-white"
            }`}
          >
            <User size={12} aria-hidden="true" className="shrink-0" />
            <span className="truncate">{player.riotId}</span>
            <span className="hidden rounded-[2px] bg-white/15 px-1 text-[11px] font-bold uppercase sm:inline">{player.region}</span>
            <span className="hidden text-[11px] text-[#DEDADD] md:inline">· {sourceTag}</span>
          </button>

          {onToggleDebugBoxes && (
            <button
              type="button"
              onClick={onToggleDebugBoxes}
              aria-label="Kiểm tra khung HUD và vùng OCR"
              aria-pressed={debugBoxes}
              title="Bật/tắt khung kiểm tra HUD, OCR 8 nhà & khay trang bị"
              className={iconBtn(debugBoxes)}
            >
              <ScanSearch size={13} aria-hidden="true" />
            </button>
          )}
          <button type="button" onClick={onToggleBoardGuide} aria-label="Bật/tắt Ghost Hex hướng dẫn vị trí trên sân" aria-pressed={boardGuide} title="Bật/Tắt Ghost Hex hướng dẫn vị trí xếp bài trên sân" className={iconBtn(boardGuide)}>
            <Hexagon size={13} aria-hidden="true" />
          </button>
          <button
            type="button"
            onClick={onToggleClickThrough}
            aria-label="Bật/tắt xuyên chuột thanh Dock (F9)"
            aria-pressed={clickThrough}
            title="Bật/Tắt xuyên chuột thanh Dock (F9)"
            className={`inline-flex h-7 items-center gap-1 rounded-[4px] border px-2 text-[11px] font-bold transition-colors ${
              clickThrough ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#5A555C] bg-[#29262A] text-white hover:border-white"
            }`}
          >
            {clickThrough ? <Lock size={11} aria-hidden="true" /> : <Unlock size={11} aria-hidden="true" />}
            <span>F9</span>
          </button>
          <button type="button" onClick={onToggleCollapsed} aria-label={collapsed ? "Mở rộng cửa sổ Overlay" : "Thu gọn thành thanh trên cùng"} aria-expanded={!collapsed} title="Thu gọn / Mở rộng" className={iconBtn(false)}>
            {collapsed ? <ChevronDown size={14} aria-hidden="true" /> : <ChevronUp size={14} aria-hidden="true" />}
          </button>
          <span aria-hidden="true" className="mx-0.5 h-4 w-px bg-[#5A555C]" />
          <button
            type="button"
            onClick={onHideOverlay}
            aria-label="Ẩn toàn bộ Overlay (Ctrl+Shift+T)"
            title="Ẩn toàn bộ Overlay (Ctrl+Shift+T)"
            className="inline-flex h-7 w-7 items-center justify-center rounded-[4px] border border-[#5A555C] bg-[#29262A] text-[#DEDADD] hover:border-[#B82035] hover:bg-[#B82035] hover:text-white"
          >
            <EyeOff size={13} aria-hidden="true" />
          </button>
        </div>
      </div>

      {/* Expandable Riot Player & Official Riot Games API Panel */}
      {!collapsed && riotPanelOpen && (
        <section aria-label="Cấu hình Riot ID và Riot API" className="border-b border-[#191719] bg-[#F5F3F0] px-3 py-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2 text-[12px]">
              <strong className="text-[#191719]">{player.riotId}</strong>
              <span className="rounded-[2px] border border-[#191719] bg-[#191719] px-1.5 py-0.5 text-[11px] font-bold uppercase leading-none text-white">{player.region}</span>
              <DataStatusBadge status={player.source === "pinned_default" ? "manual" : "recognized"} label={sourceTag} compact />
              {rankText && <span className="ctrl-num font-semibold text-[#191719]">{rankText}</span>}
              {player.wins != null && player.losses != null && (
                <span className="ctrl-num text-[11px] text-[#5A555C]">({player.wins}T – {player.losses}B)</span>
              )}
              {player.inActiveGame != null && (
                <span className={`rounded-[4px] border px-1.5 py-0.5 text-[11px] font-semibold ${player.inActiveGame ? "border-[#BFD8C8] bg-[#EDF5F0] text-[#2C563D]" : "border-[#DEDADD] bg-white text-[#5A555C]"}`}>
                  {player.inActiveGame ? "Đang trong trận" : "Ngoài trận"}
                </span>
              )}
            </div>
            <span className="inline-flex items-center gap-1 text-[11px] font-medium text-[#5A555C]">
              <ShieldCheck size={12} aria-hidden="true" />
              <span>{apiAccessLabel}</span>
            </span>
          </div>

          {player.statusMessage && <p className="mt-1 text-[11px] text-[#29262A]">{player.statusMessage}</p>}

          <form onSubmit={handleRiotSubmit} className="mt-2 grid grid-cols-1 gap-2 sm:grid-cols-[1.2fr_0.65fr_1.3fr_auto]">
            <label htmlFor="riot-player-id" className="flex flex-col gap-0.5 text-[11px] font-medium text-[#29262A]">
              <span>Riot ID (Tên#Tag)</span>
              <input id="riot-player-id" name="riotId" type="text" autoComplete="off" value={draftRiotId} onChange={(e) => setDraftRiotId(e.target.value)} placeholder="tducn#2111" className="ctrl-input min-h-[28px] text-[12px]" />
            </label>
            <label htmlFor="riot-player-region" className="flex flex-col gap-0.5 text-[11px] font-medium text-[#29262A]">
              <span>Máy chủ</span>
              <select id="riot-player-region" name="riotRegion" autoComplete="off" value={draftRegion} onChange={(e) => setDraftRegion(e.target.value)} className="ctrl-input min-h-[28px] text-[12px] uppercase">
                {REGIONS.map((r) => <option key={r} value={r}>{r.toUpperCase()}</option>)}
              </select>
            </label>
            <label htmlFor="riot-api-key" className="flex flex-col gap-0.5 text-[11px] font-medium text-[#29262A]">
              <span>Riot API Key (chỉ cần nếu chưa có Proxy)</span>
              <input id="riot-api-key" name="apiKey" type="password" autoComplete="off" value={draftApiKey} onChange={(e) => setDraftApiKey(e.target.value)} placeholder={player.apiKeyConfigured ? "Để trống để giữ cấu hình hiện tại" : "RGAPI-..."} className="ctrl-input min-h-[28px] text-[12px]" />
            </label>
            <div className="flex items-end gap-1.5">
              <button type="submit" disabled={riotSyncing} className="ctrl-btn ctrl-btn-primary min-h-[30px] px-2.5 text-[11px]">
                <RefreshCw size={12} aria-hidden="true" className={riotSyncing ? "animate-spin" : ""} />
                <span>{riotSyncing ? "Đang đồng bộ..." : "Lưu & Đồng bộ"}</span>
              </button>
              <button type="button" disabled={riotSyncing} onClick={onSyncRiot} className="ctrl-btn min-h-[30px] px-2.5 text-[11px]">Đồng bộ lại</button>
              {player.apiAccessMode === "personal_key" && onClearApiKey && (
                <button type="button" disabled={riotSyncing} onClick={onClearApiKey} className="ctrl-btn min-h-[30px] px-2.5 text-[11px]">Dùng Riot Proxy</button>
              )}
            </div>
          </form>
        </section>
      )}

      {/* Row 2: Top-Level Context Switcher (LIVE OVERLAY | COMP LIBRARY) */}
      {!collapsed && (
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#DEDADD] bg-white px-2.5 py-1.5">
          <nav role="tablist" aria-label="Điều hướng chính" className="flex flex-wrap items-center gap-1">
            {CONTEXT_TABS.map((tab, idx) => {
              const Icon = tab.icon;
              const active = context === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => onContextChange(tab.id)}
                  onKeyDown={(e) => handleContextKey(e, idx)}
                  className={`inline-flex min-h-[28px] items-center gap-1.5 rounded-[4px] border px-2.5 py-1 text-[11px] font-bold tracking-[0.03em] transition-colors ${
                    active ? "border-[#B82035] bg-[#B82035] text-white" : "border-transparent text-[#29262A] hover:border-[#DEDADD] hover:bg-[#F5F3F0]"
                  }`}
                >
                  <Icon size={13} aria-hidden="true" />
                  <span>{tab.label}</span>
                </button>
              );
            })}
          </nav>

          <div className="flex items-center gap-2 text-[11px]">
            {rankText && <span className="ctrl-num hidden rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] px-2 py-0.5 font-semibold text-[#191719] sm:inline">{rankText}</span>}
            {pinnedComp && (
              <span className="hidden max-w-[180px] truncate rounded-[4px] border border-[#E6B3BC] bg-[#FBEAEC] px-2 py-0.5 font-semibold text-[#821629] md:inline">
                Ghim: {pinnedComp.title}
              </span>
            )}
          </div>
        </div>
      )}

      {/* Status / Error Banner */}
      {statusMsg && (
        <div className="border-b border-[#DEDADD] bg-[#F5F3F0] px-2.5 py-1.5">
          {statusIsError ? (
            <div className="relative">
              <ErrorState title="Thông báo lỗi thao tác" message={statusMsg} className="py-1.5 pr-9" />
              {onDismissStatus && (
                <button type="button" onClick={onDismissStatus} aria-label="Đóng thông báo lỗi" className="absolute right-2 top-1.5 inline-flex h-7 w-7 items-center justify-center rounded-[4px] text-[#8F2222] hover:bg-[#EAB9B9]/40">
                  <X size={13} aria-hidden="true" />
                </button>
              )}
            </div>
          ) : (
            <div role="status" className="flex items-center justify-between gap-2 rounded-[4px] border border-[#C1D3E3] bg-[#EDF3F8] px-2.5 py-1 text-[12px] font-medium text-[#32506D]">
              <span className="min-w-0 truncate">{statusMsg}</span>
              {onDismissStatus && (
                <button type="button" onClick={onDismissStatus} aria-label="Đóng thông báo" className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[4px] text-[#32506D] hover:bg-[#C1D3E3]/40">
                  <X size={13} aria-hidden="true" />
                </button>
              )}
            </div>
          )}
        </div>
      )}

      {/* Compact single-line live strip while in COMP LIBRARY */}
      {!collapsed && context === "library" && (
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#DEDADD] bg-[#EFEEEC] px-3 py-1 text-[11px]">
          <div className="ctrl-num flex flex-wrap items-center gap-3 font-semibold text-[#191719]">
            <span>VÒNG {normalized.round.display}</span>
            <span>CẤP {normalized.level.display}</span>
            <span>VÀNG {normalized.gold.display}</span>
            <span>MÁU {normalized.hp.display}</span>
            <span className="font-bold text-[#B82035]">{economy.actionLabel}</span>
          </div>
          <button type="button" onClick={() => onContextChange("live")} className="inline-flex min-h-[28px] items-center rounded-[4px] px-2 font-semibold text-[#B82035] hover:bg-white hover:underline">
            Mở Live Overlay →
          </button>
        </div>
      )}
    </header>
  );
}

export function LiveTelemetryPanel({ snapshot, normalized, augmentByName, onScanAugments }: LiveTelemetryPanelProps) {
  const [shopExpanded, setShopExpanded] = useState(true);
  const { economy, rollOdds } = snapshot;
  const isLowHp = normalized.hp.value !== null && normalized.hp.value <= 28;
  const isUrgentEcon = economy.action === "stabilize" || isLowHp;

  return (
    <section aria-label="Thanh chỉ số trực tiếp" className="border-b border-[#DEDADD] bg-[#F5F3F0]">
      <div className="space-y-1.5 border-b border-[#DEDADD] px-3 py-2">
        <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-4 lg:grid-cols-[repeat(4,minmax(0,1fr))_minmax(220px,1.5fr)]">
          <MetricTile label="VÒNG" value={normalized.round.value ? normalized.round.display : null} status={normalized.round.status} className="py-1.5" />
          <MetricTile label="CẤP" value={normalized.level.value} status={normalized.level.status} subtext={normalized.xp.value ? `XP ${normalized.xp.display}${normalized.xp.status === "recognized" ? "" : " · cũ"}` : undefined} className="py-1.5" />
          <MetricTile
            label="VÀNG"
            value={normalized.gold.value}
            status={normalized.gold.status}
            subtext={economy.nextInterestThreshold > 0 ? `Mốc ${economy.nextInterestThreshold}g${economy.goldToInterest > 0 ? ` (-${economy.goldToInterest})` : " (Max)"}` : undefined}
            className="py-1.5"
          />
          <MetricTile label="MÁU" value={normalized.hp.value} status={normalized.hp.status} emphasis={isLowHp ? "error" : "default"} className="py-1.5" />

          <div className={`col-span-2 flex flex-col justify-center rounded-[4px] border bg-white px-2.5 py-1.5 sm:col-span-4 lg:col-span-1 ${isUrgentEcon ? "border-[#E6B3BC] border-l-[3px] border-l-[#B82035]" : "border-[#DEDADD] border-l-[3px] border-l-[#191719]"}`}>
            <div className="flex flex-wrap items-center justify-between gap-1.5">
              <span className="text-[12px] font-bold text-[#191719]">{economy.actionLabel}</span>
              {economy.tempoNote && <span className="text-[11px] font-medium text-[#5A555C]">{economy.tempoNote}</span>}
            </div>
            <p className="mt-0.5 text-[12px] leading-snug text-[#29262A]">{economy.reason}</p>
          </div>
        </div>

        {rollOdds && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-[4px] border border-[#DEDADD] bg-white px-2.5 py-1 text-[11px]">
            <span className="font-semibold text-[#5A555C]">Tỷ lệ Cấp {rollOdds.level}:</span>
            <div className="ctrl-num flex flex-wrap items-center gap-2 font-bold text-[#191719]">
              {rollOdds.odds.map((pct, i) => <span key={i}><span className="text-[#5A555C]">{i + 1}v:</span>{pct}%</span>)}
            </div>
          </div>
        )}
      </div>

      <div className="px-3 py-1.5">
        <div className="flex flex-wrap items-center justify-between gap-1.5">
          <div className="flex items-center gap-1.5">
            <span className="text-[11px] font-bold uppercase tracking-[0.04em] text-[#5A555C]">CỬA HÀNG (OCR)</span>
            <DataStatusBadge status={normalized.shop.status} compact />
          </div>
          <div className="flex items-center gap-1.5">
            <button type="button" onClick={onScanAugments} title="Quét và đính thông tin lên 3 thẻ Lõi giữa màn hình ngay" className="ctrl-btn ctrl-btn-primary min-h-[28px] px-2 py-0.5 text-[11px]">
              <ScanSearch size={12} aria-hidden="true" />
              <span>Quét 3 Lõi</span>
            </button>
            <button type="button" aria-expanded={shopExpanded} onClick={() => setShopExpanded((v) => !v)} className="ctrl-btn min-h-[28px] px-2 py-0.5 text-[11px]">
              {shopExpanded ? "Thu gọn" : "Hiện Cửa hàng"}
            </button>
          </div>
        </div>

        {shopExpanded && (
          <div className="mt-1.5 space-y-2">
            <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-5">
              {normalized.shop.items.length > 0 ? (
                normalized.shop.items.map((slot) => (
                  <ShopSlotCard key={slot.slot} slot={slot.slot} name={slot.championName} rawText={slot.rawText} iconUrl={slot.iconUrl} cost={slot.cost} traits={slot.traits} shouldBuy={slot.shouldBuy} highlightReason={slot.highlightReason} status={slot.status} />
                ))
              ) : (
                <div className="col-span-full rounded-[4px] border border-dashed border-[#C5BFC4] bg-[#EFEEEC]/70 px-2.5 py-1.5 text-center text-[11px] text-[#5A555C]">
                  {normalized.shop.detail}
                </div>
              )}
            </div>

            {normalized.augments.items.length > 0 && (
              <div className="border-t border-[#DEDADD] pt-1.5">
                <div className="mb-1 flex items-center justify-between gap-2 text-[11px]">
                  <span className="font-bold uppercase tracking-[0.04em] text-[#191719]">3 Lõi công nghệ đang chọn</span>
                  <span className="font-medium text-[#5A555C]">Đã neo lên Spatial HUD</span>
                </div>
                <div className="grid grid-cols-1 gap-1.5 md:grid-cols-3">
                  {normalized.augments.items.map((aug) => {
                    const title = aug.name || aug.rawText || "--";
                    return (
                      <AugmentCard key={aug.slot} name={aug.name} rawText={aug.rawText} iconUrl={aug.iconUrl || augmentByName.get(title)?.iconUrl} tier={aug.tier} rarity={aug.rarity} description={aug.description} recommended={aug.recommended} reason={aug.reason} status={aug.status} />
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
