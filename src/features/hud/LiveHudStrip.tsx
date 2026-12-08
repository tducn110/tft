import { ChevronDown, ChevronUp, Eye, EyeOff, Hexagon, Lock, Unlock } from "lucide-react";
import AssetIcon, { TIER_BADGE, costBorderClass } from "../../components/ui/AssetIcon";
import type { WidgetKey } from "../calibrate/CalibrateTab";
import type {
  AugmentInfo,
  ChampionInfo,
  EconomyAdvice,
  LiveGameState,
  RollOdds,
  TraitInfo,
} from "../../types";

const ODDS_COLORS = ["text-slate-300", "text-emerald-300", "text-sky-300", "text-fuchsia-300", "text-amber-300"];

export default function LiveHudStrip({
  state,
  economy,
  rollOdds,
  clickThrough,
  debugBoxes,
  boardGuide,
  collapsed,
  statusMsg,
  hidden,
  championByApi,
  augmentByName,
  traitByName,
  onToggleBoardGuide,
  onToggleDebugBoxes,
  onToggleSourceMode,
  onToggleClickThrough,
  onToggleCollapsed,
  onHideOverlay,
  onScanAugments,
  onStepMock,
}: {
  state: LiveGameState;
  economy: EconomyAdvice;
  rollOdds: RollOdds | null;
  clickThrough: boolean;
  debugBoxes: boolean;
  boardGuide: boolean;
  collapsed: boolean;
  statusMsg: string | null;
  hidden: WidgetKey[];
  championByApi: Map<string, ChampionInfo>;
  augmentByName: Map<string, AugmentInfo>;
  traitByName: Map<string, TraitInfo>;
  onToggleBoardGuide: () => void;
  onToggleDebugBoxes: () => void;
  onToggleSourceMode: () => void;
  onToggleClickThrough: () => void;
  onToggleCollapsed: () => void;
  onHideOverlay: () => void;
  onScanAugments: () => void;
  onStepMock: () => void;
}) {
  const roundLabel = state.round.stage > 0 ? `${state.round.stage}-${state.round.round}` : "--";
  const board = state.board;
  const hasBoardInfo =
    Boolean(board) &&
    ((board?.occupiedHexes.length ?? 0) > 0 ||
      (board?.observedTraits.length ?? 0) > 0 ||
      Boolean(board?.inspectedUnit) ||
      Boolean(board?.positioning));

  return (
    <>
      <div
        data-tauri-drag-region={!clickThrough ? true : undefined}
        className="hex-header flex items-center justify-between gap-1.5 rounded-t-xl px-2.5 py-2 cursor-move"
      >
        <div
          data-tauri-drag-region={!clickThrough ? true : undefined}
          className="flex min-w-0 items-center gap-1.5"
        >
          <span
            className={`h-2 w-2 shrink-0 rounded-full ${
              state.source === "mock"
                ? "bg-cyan-400 shadow-[0_0_8px_#22d3ee]"
                : state.connected
                  ? "bg-emerald-400 shadow-[0_0_8px_#34d399]"
                  : "bg-slate-500"
            }`}
          />
          <span className="truncate text-[11px] font-extrabold tracking-wider text-amber-200">
            TFT OVERLAY
          </span>
          <span className="shrink-0 rounded border border-amber-400/30 bg-slate-950/80 px-1.5 py-0.5 text-[10px] font-semibold text-amber-100">
            {state.source === "mock"
              ? `DEMO ${roundLabel}`
              : state.ocrActive
                ? `OCR ${state.ocrLatencyMs}ms`
                : state.liveApiConnected
                  ? "LIVE API"
                  : "CHỜ TFT"}
          </span>
          {collapsed && (
            <span className="truncate text-[10px] font-bold text-cyan-300">
              {economy.actionLabel}
            </span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <button
            onClick={onToggleBoardGuide}
            title="Bật/Tắt Ghost Hex hướng dẫn vị trí xếp bài trên sân"
            className={`rounded border p-1 text-[10px] ${
              boardGuide
                ? "border-amber-300/75 bg-amber-500/20 text-amber-100"
                : "border-slate-700/80 bg-slate-900/90 text-slate-400 hover:text-slate-100"
            }`}
          >
            <Hexagon size={12} />
          </button>
          <button
            onClick={onToggleDebugBoxes}
            title="Bật/Tắt khung dây OCR/CV trên màn hình Game"
            className={`rounded border p-1 text-[10px] ${
              debugBoxes
                ? "border-cyan-300 bg-cyan-500/25 text-cyan-100"
                : "border-slate-700/80 bg-slate-900/90 text-slate-400 hover:text-slate-100"
            }`}
          >
            <Eye size={12} />
          </button>
          <button
            onClick={onToggleSourceMode}
            title="Chuyển chế độ Live / Demo Mock"
            className="rounded border border-slate-700/80 bg-slate-900/90 px-1.5 py-0.5 text-[10px] font-semibold text-slate-200 hover:border-amber-400/60"
          >
            {state.source === "mock" ? "Live" : "Demo"}
          </button>
          <button
            onClick={onToggleClickThrough}
            title="Bật/Tắt xuyên chuột thanh Dock (F9)"
            className={`flex items-center gap-0.5 rounded border px-1.5 py-0.5 text-[10px] font-bold ${
              clickThrough
                ? "border-amber-300 bg-amber-500/25 text-amber-100"
                : "border-slate-700/80 bg-slate-900/90 text-slate-200 hover:border-amber-400/50"
            }`}
          >
            {clickThrough ? <Lock size={11} /> : <Unlock size={11} />}
            <span>F9</span>
          </button>
          <button
            onClick={onToggleCollapsed}
            title="Thu gọn thành thanh Top Pill / Mở rộng Drawer"
            className="rounded border border-slate-700/80 bg-slate-900/90 p-1 text-slate-300 hover:text-amber-200"
          >
            {collapsed ? <ChevronDown size={13} /> : <ChevronUp size={13} />}
          </button>
          <button
            onClick={onHideOverlay}
            title="Ẩn toàn bộ Overlay (Ctrl+Shift+T)"
            className="rounded border border-slate-700/80 bg-slate-900/90 p-1 text-slate-400 hover:text-rose-200"
          >
            <EyeOff size={12} />
          </button>
        </div>
      </div>

      {statusMsg && (
        <p role="status" className="border-b border-slate-800 px-2.5 py-1 text-[10px] text-amber-200">
          {statusMsg}
        </p>
      )}

      {!collapsed && (
        <>
          <div
            hidden={hidden.includes("stats") && hidden.includes("economy") && (hidden.includes("odds") || !rollOdds)}
            className="border-b border-slate-800/85 px-2.5 py-2"
          >
            {!hidden.includes("stats") && (
              <div className="grid grid-cols-4 gap-1.5 text-center">
                <StatPill label="VÒNG" value={roundLabel} accent="text-cyan-300" />
                <StatPill label="CẤP" value={`${state.level ?? "--"}`} accent="text-indigo-300" />
                <StatPill label="VÀNG" value={`${state.gold ?? "--"}`} accent="text-amber-300" />
                <StatPill label="MÁU" value={`${state.hp ?? "--"}`} accent="text-emerald-300" />
              </div>
            )}

            {!hidden.includes("economy") && (
              <div className="hex-card-gold mt-2 rounded-lg px-2.5 py-1.5">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[11px] font-extrabold text-amber-200">
                    {economy.actionLabel}
                  </span>
                  {economy.nextInterestThreshold > 0 && (
                    <span className="text-[10px] font-semibold text-amber-100/85">
                      Mốc {economy.nextInterestThreshold}g
                      {economy.goldToInterest > 0 ? ` (-${economy.goldToInterest})` : " (Max)"}
                    </span>
                  )}
                </div>
                <p className="mt-0.5 text-[10px] leading-snug text-slate-200">{economy.reason}</p>
                {economy.tempoNote && (
                  <p className="mt-0.5 text-[10px] font-medium text-cyan-300">{economy.tempoNote}</p>
                )}
              </div>
            )}

            {rollOdds && !hidden.includes("odds") && (
              <div className="mt-1.5 flex items-center justify-between rounded border border-slate-800 bg-slate-950/80 px-2 py-1 text-[10px]">
                <span className="font-semibold text-slate-400">Tỷ lệ Cấp {rollOdds.level}:</span>
                <div className="flex items-center gap-2 font-mono font-bold">
                  {rollOdds.odds.map((pct, i) => (
                    <span key={i} className={ODDS_COLORS[i]}>
                      {i + 1}v:{pct}%
                    </span>
                  ))}
                </div>
              </div>
            )}

            {hasBoardInfo && board && (
              <div className="hex-card-cyan mt-1.5 rounded-md px-2 py-1.5 text-[10px]">
                <div className="flex items-center justify-between gap-1.5">
                  <span className="font-bold text-cyan-200">
                    BÀN CỜ: {board.occupiedHexes.length} tướng trên sân
                    {board.benchSlots.length > 0 ? ` · ${board.benchSlots.length} hàng chờ` : ""}
                  </span>
                  {board.inspectedUnit && (
                    <span className="inline-flex items-center gap-1 rounded border border-amber-400/40 bg-slate-950/80 px-1.5 py-0.5 text-amber-100">
                      <AssetIcon
                        src={
                          board.inspectedUnit.iconUrl ||
                          championByApi.get(board.inspectedUnit.apiName.toLowerCase())?.iconUrl
                        }
                        name={board.inspectedUnit.name}
                        cost={board.inspectedUnit.cost}
                        size="xs"
                      />
                      <span>Soi: {board.inspectedUnit.name}</span>
                    </span>
                  )}
                </div>
                {board.observedTraits.length > 0 && (
                  <div className="mt-1 flex flex-wrap gap-1">
                    {board.observedTraits.slice(0, 5).map((tr) => (
                      <span
                        key={tr.id}
                        className="inline-flex items-center gap-1 rounded border border-slate-700/80 bg-slate-950/75 px-1.5 py-0.5 text-[9px] text-slate-200"
                      >
                        <AssetIcon
                          src={tr.iconUrl || traitByName.get(tr.name)?.iconUrl}
                          name={tr.name}
                          size="xs"
                          rounded="sm"
                        />
                        <span>
                          {tr.count ? `${tr.count} ` : ""}
                          {tr.name}
                        </span>
                      </span>
                    ))}
                  </div>
                )}
                {board.positioning && (
                  <div className="mt-1 truncate text-[10px] font-semibold text-amber-200">
                    {board.positioning.summary}
                  </div>
                )}
              </div>
            )}
          </div>

          <div
            hidden={state.source === "live" && hidden.includes("shop") && hidden.includes("augments")}
            className="border-b border-slate-800/85 px-2.5 py-2"
          >
            <div className="mb-1.5 flex items-center justify-between text-[10px] font-bold text-slate-400">
              <span>{hidden.includes("shop") ? "" : "CỬA HÀNG (OCR)"}</span>
              <div className="flex items-center gap-1">
                {state.source === "live" && !hidden.includes("augments") && (
                  <button
                    onClick={onScanAugments}
                    title="Quét và đính thông tin lên 3 thẻ Lõi giữa màn hình ngay"
                    className="rounded border border-fuchsia-400/50 bg-fuchsia-500/20 px-2 py-0.5 text-[10px] font-bold text-fuchsia-200 hover:bg-fuchsia-500/35"
                  >
                    Quét 3 Lõi
                  </button>
                )}
                {state.source === "mock" && (
                  <button
                    onClick={onStepMock}
                    className="rounded border border-cyan-400/50 bg-cyan-500/20 px-2 py-0.5 text-[10px] font-bold text-cyan-100 hover:bg-cyan-500/35"
                  >
                    Đổi vòng Demo
                  </button>
                )}
              </div>
            </div>

            {!hidden.includes("shop") && (
              <div className="grid grid-cols-5 gap-1">
                {state.shop.map((slot) => {
                  const label = slot.matchedChampion || slot.rawText || "--";
                  const champ = slot.matchedApiName ? championByApi.get(slot.matchedApiName.toLowerCase()) : undefined;
                  return (
                    <div
                      key={slot.slot}
                      title={slot.highlightReason ?? label}
                      className={`flex flex-col items-center gap-0.5 rounded-md border px-1 py-1 text-center ${
                        slot.shouldBuy
                          ? "border-amber-300 bg-amber-500/20 text-amber-100 shadow-[0_0_12px_rgba(200,155,60,0.35)]"
                          : `bg-slate-950/75 ${costBorderClass(slot.cost)}`
                      }`}
                    >
                      {slot.matchedChampion ? (
                        <AssetIcon src={slot.iconUrl || champ?.iconUrl} name={label} cost={slot.cost} size="sm" />
                      ) : (
                        <span className="flex h-5 w-5 items-center justify-center rounded border border-slate-800 bg-slate-900 text-[9px] text-slate-500">-</span>
                      )}
                      <span className="w-full truncate text-[10px] font-bold">{label}</span>
                      <span className="text-[9px] font-semibold opacity-90">{slot.shouldBuy ? "MUA" : slot.cost ? `${slot.cost}v` : "-"}</span>
                    </div>
                  );
                })}
              </div>
            )}

            {!hidden.includes("augments") && state.augments.length > 0 && (
              <div className="mt-2 border-t border-slate-800/80 pt-1.5">
                <div className="mb-1 flex items-center justify-between text-[10px] font-bold text-cyan-300">
                  <span>3 LÕI ĐANG HIỆN TRÊN MÀN HÌNH</span>
                  <span className="text-[9px] text-amber-200/80">Đã neo lên Spatial HUD</span>
                </div>
                <div className="grid grid-cols-3 gap-1">
                  {state.augments.map((aug) => {
                    const title = aug.matchedAugment || aug.rawText || "--";
                    return (
                      <div
                        key={aug.slot}
                        title={aug.description || title}
                        className={`rounded-md border p-1.5 text-left ${
                          aug.recommended
                            ? "border-amber-300 bg-amber-500/20 ring-1 ring-amber-300/50"
                            : "border-slate-800 bg-slate-950/80"
                        }`}
                      >
                        <div className="flex items-center gap-1">
                          <AssetIcon
                            src={aug.iconUrl || augmentByName.get(title)?.iconUrl}
                            name={title}
                            size="xs"
                            rounded="sm"
                          />
                          <span className="min-w-0 flex-1 truncate text-[10px] font-bold text-slate-100">
                            {title}
                          </span>
                          {aug.tier && (
                            <span
                              className={`shrink-0 rounded border px-1 text-[9px] font-extrabold ${
                                TIER_BADGE[aug.tier] ?? "border-slate-700 text-slate-300"
                              }`}
                            >
                              {aug.tier}
                            </span>
                          )}
                        </div>
                        <div className="mt-0.5 truncate text-[9px] font-semibold text-amber-200/90">
                          {aug.recommended ? "NÊN CHỌN" : aug.reason || aug.rarity || "-"}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        </>
      )}
    </>
  );
}

function StatPill({ label, value, accent }: { label: string; value: string; accent: string }) {
  return (
    <div className="hex-card rounded-md px-1.5 py-1">
      <div className="text-[9px] font-bold tracking-wider text-slate-400">{label}</div>
      <div className={`text-xs font-extrabold ${accent}`}>{value}</div>
    </div>
  );
}
