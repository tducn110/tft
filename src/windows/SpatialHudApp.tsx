import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Check, Star } from "lucide-react";
import AssetIcon, { TIER_BADGE } from "../components/ui/AssetIcon";
import {
  augmentOverlayStyle,
  boardHexOverlayStyle,
  defaultBoardHexRect,
  defaultInspectPanelRect,
  defaultItemBenchSlotRect,
  defaultUnitInspectPanelRect,
  projectAnchoredRect,
  rectToPercentStyle,
  shopOverlayStyle,
} from "../coords";
import type { HudAnchor } from "../coords";
import type {
  AugmentChoiceState,
  OverlaySnapshot,
  ShopSlotState,
  TargetHexMarker,
} from "../types";

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

// A held-over (stale) reading must not look like a live one: dim it and tag it "(cũ)".
const pillStale = (status?: string) => (status === "stale" ? " (cũ)" : "");
const pillAge = (status?: string) => (status === "stale" ? "opacity-60 italic" : undefined);

export function SpatialHudCanvas({ snapshot }: { snapshot: OverlaySnapshot | null }) {
  if (!snapshot) {
    return <div className="spatial-hud-root pointer-events-none h-screen w-screen overflow-hidden" />;
  }

  const { state, economy, calibration, debugBoxes, pinnedComp, boardGuide = true, resolvedLayout } = snapshot;
  const activeBuys = state.shop.filter((s) => s.shouldBuy);
  const positioning = state.board?.positioning;
  const showGhostHexes = Boolean(
    boardGuide && pinnedComp && positioning && state.augments.length === 0,
  );
  const showMiniPill = Boolean(state.windowAttached || state.connected || debugBoxes);
  const roundLabel = state.round.stage > 0 && state.round.round > 0 ? `${state.round.stage}-${state.round.round}` : "--";
  const statusTag = state.ocrActive ? `OCR ${state.ocrLatencyMs}ms` : state.liveApiConnected ? "LIVE API" : "CHỜ OCR";

  return (
    <div
      aria-label="TFT Spatial HUD"
      className="spatial-hud-root pointer-events-none relative h-screen w-screen overflow-hidden select-none"
    >
      {/* Compact Always-On Mini Live HUD Pill in top-left dead margin (never overlaps Stage or Trait Tracker) */}
      {showMiniPill && (
        <div
          data-spatial-pill="true"
          style={{ left: "0.8%", top: "0.8%" }}
          className="ctrl-num absolute flex items-center gap-2 rounded-[4px] border border-[#5A555C] bg-[#191719]/90 px-2.5 py-1 text-[11px] font-semibold text-white shadow-[0_4px_12px_rgba(25,23,25,0.28)]"
        >
          <span className="rounded-[2px] bg-[#B82035] px-1.5 py-0.5 text-[10px] font-bold tracking-[0.04em]">
            TFT OVERLAY
          </span>
          <span>Vòng {roundLabel}</span>
          <span className={pillAge(state.observations?.level?.status)}>Cấp {state.level ?? "--"}{pillStale(state.observations?.level?.status)}</span>
          <span className={pillAge(state.observations?.gold?.status)}>{state.gold ?? "--"}g{pillStale(state.observations?.gold?.status)}</span>
          <span className={pillAge(state.observations?.hp?.status)}>{state.hp ?? "--"} HP{pillStale(state.observations?.hp?.status)}</span>
          <span className="text-[#FBEAEC]">{economy.actionLabel}</span>
          {pinnedComp && (
            <span className="max-w-[140px] truncate rounded-[2px] border border-[#5A555C] bg-[#29262A] px-1.5 py-0.5 text-[10px]">
              {pinnedComp.title}
            </span>
          )}
          <span className="text-[#DEDADD]">{statusTag} · F8 Lõi</span>
        </div>
      )}
      {/* Ghost Hex Board Positioning Markers (hidden while 3-Augment modal is open) */}
      {showGhostHexes &&
        positioning?.markers.map((marker: TargetHexMarker) => {
          const pos = boardHexOverlayStyle(marker.boardIndex, calibration, state.windowSize, resolvedLayout);
          const status = marker.matchStatus ?? (marker.occupied ? "occupied_unverified" : "empty");
          const markerStyle =
            status === "exact"
              ? "border-[#477B5C] bg-[#EDF5F0]/95 text-[#2C563D]"
              : status === "wrong_unit"
                ? "border-[#C23838] bg-[#FDECEC]/95 text-[#8F2222]"
                : status === "occupied_unverified"
                  ? "border-[#52779B] bg-[#EDF3F8]/95 text-[#32506D]"
                  : marker.isCarry
                    ? "spatial-hud-card-priority text-[#191719]"
                    : "spatial-hud-card text-[#191719]";

          return (
            <div
              key={`hex-${marker.boardIndex}`}
              data-spatial-hex={marker.boardIndex}
              data-hex-status={status}
              style={pos}
              className={`absolute -translate-x-1/2 flex items-center gap-1 rounded-[4px] border px-1.5 py-0.5 ${markerStyle}`}
            >
              <AssetIcon
                src={marker.iconUrl}
                name={marker.name}
                cost={marker.cost}
                size="xs"
                rounded="sm"
              />
              {status === "exact" ? (
                <span className="inline-flex items-center gap-0.5 text-[11px] font-bold">
                  <Check size={11} aria-hidden="true" />
                  <span className="max-w-[72px] truncate">{marker.name}</span>
                </span>
              ) : status === "wrong_unit" ? (
                <span className="max-w-[96px] truncate text-[11px] font-bold">
                  Sai: {marker.detectedUnitName ?? "?"}
                </span>
              ) : status === "occupied_unverified" ? (
                <span className="inline-flex items-center gap-0.5 text-[11px] font-bold">
                  <Check size={11} aria-hidden="true" />
                  <span>CV</span>
                </span>
              ) : (
                <>
                  {marker.isCarry && (
                    <span className="rounded-[2px] bg-[#B82035] px-1 py-0.25 text-[11px] font-bold leading-none text-white">
                      C
                    </span>
                  )}
                  <span className="max-w-[80px] truncate text-[11px] font-bold">
                    {marker.name}
                  </span>
                </>
              )}
            </div>
          );
        })}

      {/* 3 In-Game Augment Cards — anchored strictly below each augment title crop */}
      {state.augments.map((aug: AugmentChoiceState) => {
        const resolvedRect = resolvedLayout?.augmentSlots?.[aug.slot];
        const slotRect = resolvedRect ?? calibration.augmentSlots[aug.slot];
        if (!slotRect) return null;
        const pos = augmentOverlayStyle(slotRect, calibration, state.windowSize, Boolean(resolvedRect));
        const title = aug.matchedAugment || aug.rawText || "--";
        return (
          <div
            key={`aug-${aug.slot}`}
            data-spatial-augment={aug.slot}
            style={pos}
            className={`absolute px-3 py-2 text-left ${
              aug.recommended ? "spatial-hud-card-priority" : "spatial-hud-card"
            }`}
          >
            <div className="flex items-start justify-between gap-2">
              <div className="flex min-w-0 items-center gap-2">
                <AssetIcon
                  src={aug.iconUrl}
                  name={title}
                  cost={aug.recommended ? 5 : 3}
                  size="md"
                />
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5">
                    {aug.tier && (
                      <span
                        className={`shrink-0 rounded-[2px] border px-1.5 py-0.5 text-[11px] font-bold leading-none ${
                          TIER_BADGE[aug.tier] ?? "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]"
                        }`}
                      >
                        {aug.tier}
                      </span>
                    )}
                    <span className="truncate text-[12px] font-bold text-[#191719]">
                      {title}
                    </span>
                  </div>
                  <div className="mt-0.5 truncate text-[11px] font-medium text-[#5A555C]">
                    {aug.reason || (aug.rarity ? `Bậc ${aug.rarity}` : "Đã nhận diện")}
                  </div>
                </div>
              </div>
              {aug.recommended && (
                <span className="inline-flex shrink-0 items-center gap-1 rounded-[2px] bg-[#B82035] px-1.5 py-0.5 text-[11px] font-bold tracking-wide text-white">
                  <Star size={11} aria-hidden="true" />
                  <span>NÊN CHỌN</span>
                </span>
              )}
            </div>

            {aug.description && (
              <p className="mt-1.5 line-clamp-2 border-t border-[#DEDADD] pt-1.5 text-[11px] leading-snug text-[#29262A]">
                {aug.description.replace(/\n+/g, " · ")}
              </p>
            )}
            {pinnedComp && (
              <div className="mt-1 truncate text-[11px] font-semibold text-[#5A555C]">
                Bài ghim: <span className="text-[#191719]">{pinnedComp.title}</span>
              </div>
            )}
          </div>
        );
      })}

      {/* 5 In-Game Shop Buy Highlights — anchored strictly above shop portrait cards */}
      {activeBuys.map((slot: ShopSlotState) => {
        const resolvedRect = resolvedLayout?.shopSlots?.[slot.slot];
        const slotRect = resolvedRect ?? calibration.shopSlots[slot.slot];
        if (!slotRect) return null;
        const pos = shopOverlayStyle(slotRect, calibration, state.windowSize, Boolean(resolvedRect));
        const isCore = Boolean(slot.highlightReason?.includes("chủ lực"));
        const champName = slot.matchedChampion || slot.rawText || "--";
        return (
          <div
            key={`shop-${slot.slot}`}
            data-spatial-shop={slot.slot}
            style={pos}
            className={`absolute flex items-center gap-1.5 px-2 py-1 text-left ${
              isCore ? "spatial-hud-card-priority" : "spatial-hud-card"
            }`}
          >
            <AssetIcon src={slot.iconUrl} name={champName} cost={slot.cost} size="sm" />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1 text-[11px] font-bold">
                <span
                  className={`shrink-0 rounded-[2px] px-1 py-0.25 text-[11px] font-bold leading-none text-white ${
                    isCore ? "bg-[#B82035]" : "bg-[#191719]"
                  }`}
                >
                  MUA
                </span>
                <span className="truncate text-[#191719]">{champName}</span>
              </div>
              <div className="truncate text-[11px] text-[#5A555C]">
                {slot.highlightReason ?? "Khớp bài đang ghim"}
              </div>
            </div>
          </div>
        );
      })}

      {/* Live OCR & Board CV Calibration Wireframe */}
      {debugBoxes && (
        <div data-spatial-debug="true" className="absolute inset-0">
          {[
            { r: resolvedLayout?.stage ?? calibration.stage, label: "VÒNG", color: "outline-[#52779B]", anchor: "center" as HudAnchor, pre: Boolean(resolvedLayout?.stage) },
            { r: resolvedLayout?.gold ?? calibration.gold, label: "VÀNG", color: "outline-[#B27B28]", anchor: "center" as HudAnchor, pre: Boolean(resolvedLayout?.gold) },
            { r: resolvedLayout?.level ?? calibration.level, label: "CẤP", color: "outline-[#191719]", anchor: "center" as HudAnchor, pre: Boolean(resolvedLayout?.level) },
            ...((resolvedLayout?.traitPanel ?? calibration.traitPanel)
              ? [{ r: (resolvedLayout?.traitPanel ?? calibration.traitPanel)!, label: "TỘC/HỆ", color: "outline-[#477B5C]", anchor: "left" as HudAnchor, pre: Boolean(resolvedLayout?.traitPanel) }]
              : []),
            { r: resolvedLayout?.unitInspectPanel ?? calibration.unitInspectPanel ?? defaultUnitInspectPanelRect(), label: "SOI TƯỚNG", color: "outline-[#B82035]/80", anchor: "right" as HudAnchor, pre: Boolean(resolvedLayout?.unitInspectPanel) },
            ...(resolvedLayout?.augmentSlots ?? calibration.augmentSlots).map((r, i) => ({
              r,
              label: `LÕI ${i + 1}`,
              color: "outline-[#B82035]",
              anchor: "center" as HudAnchor,
              pre: Boolean(resolvedLayout?.augmentSlots?.[i]),
            })),
            ...(resolvedLayout?.shopSlots ?? calibration.shopSlots).map((r, i) => ({
              r,
              label: `SHOP ${i + 1}`,
              color: "outline-[#477B28]",
              anchor: "center" as HudAnchor,
              pre: Boolean(resolvedLayout?.shopSlots?.[i]),
            })),
            ...Array.from({ length: 28 }, (_, i) => ({
              r: resolvedLayout?.boardHexes?.[i] ?? calibration.boardHexes?.[i] ?? defaultBoardHexRect(i),
              label: `H${i + 1}`,
              color: "outline-[#B27B28]/80",
              anchor: "center" as HudAnchor,
              pre: Boolean(resolvedLayout?.boardHexes?.[i]),
            })),
            ...Array.from({ length: 10 }, (_, i) => ({
              r: resolvedLayout?.itemBenchSlots?.[i] ?? calibration.itemBenchSlots?.[i] ?? defaultItemBenchSlotRect(i),
              label: `ĐỒ ${i + 1}`,
              color: "outline-[#52779B]/85",
              anchor: "center" as HudAnchor,
              pre: Boolean(resolvedLayout?.itemBenchSlots?.[i]),
            })),
          ].map((box, idx) => {
            const adj = box.pre ? box.r : projectAnchoredRect(box.r, calibration, state.windowSize, box.anchor);
            return (
              <div
                key={`dbg-${idx}`}
                style={rectToPercentStyle(adj)}
                className={`absolute bg-transparent outline-2 outline-offset-1 ${box.color}`}
              >
                <span className="spatial-hud-chip absolute -top-4 left-0 px-1 text-[9px] font-bold leading-tight">
                  {box.label}
                </span>
              </div>
            );
          })}
          {/* Tall right-side 8-player lobby inspect column */}
          <div
            data-spatial-inspect="8-players"
            style={rectToPercentStyle(
              resolvedLayout?.inspectPanel ??
                projectAnchoredRect(
                  calibration.inspectPanel ?? defaultInspectPanelRect(),
                  calibration,
                  state.windowSize,
                  "right",
                ),
            )}
            className="absolute bg-transparent outline-2 outline-offset-1 outline-[#B82035]"
          >
            <span className="spatial-hud-chip absolute -top-4 left-0 border-[#B82035] bg-[#B82035] px-1 text-[9px] font-bold leading-tight text-white">
              SOI 8 NHÀ
            </span>
            <div className="grid h-full w-full grid-rows-8 divide-y divide-[#B82035]/70">
              {Array.from({ length: 8 }, (_, idx) => (
                <span
                  key={idx}
                  className="ctrl-num flex items-center pl-1 text-[10px] font-bold leading-none text-white drop-shadow-[0_1px_2px_rgba(25,23,25,0.95)]"
                >
                  P{idx + 1}
                </span>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export default function SpatialHudApp() {
  const [snapshot, setSnapshot] = useState<OverlaySnapshot | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    let disposed = false;

    (async () => {
      try {
        let received = false;
        unlisten = await listen<OverlaySnapshot>("overlay:snapshot", (ev) => {
          if (!disposed) {
            received = true;
            setSnapshot(ev.payload);
          }
        });
        if (disposed) {
          unlisten();
          return;
        }
        const snap = await invoke<OverlaySnapshot>("get_snapshot");
        if (!disposed && !received) setSnapshot(snap);
      } catch (err) {
        console.error("Spatial HUD IPC initialization failed", err);
      }
    })();

    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, []);

  return <SpatialHudCanvas snapshot={snapshot} />;
}
