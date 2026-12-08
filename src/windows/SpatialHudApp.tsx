import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import AssetIcon, { TIER_BADGE } from "../components/ui/AssetIcon";
import {
  adjustNormalizedRect,
  augmentOverlayStyle,
  boardHexOverlayStyle,
  defaultBoardHexRect,
  rectToPercentStyle,
  shopOverlayStyle,
} from "../coords";
import type {
  AugmentChoiceState,
  OverlaySnapshot,
  ShopSlotState,
  TargetHexMarker,
} from "../types";

function rarityFrame(rarity: string, recommended: boolean): string {
  if (recommended) {
    return "border-amber-300/95 bg-[#080c15]/95 shadow-[0_8px_28px_rgba(200,155,60,0.45)] ring-1 ring-amber-300/65";
  }
  if (rarity === "Kim Cương") {
    return "border-fuchsia-300/80 bg-[#080c15]/93 shadow-[0_6px_20px_rgba(217,70,239,0.28)]";
  }
  if (rarity === "Vàng") {
    return "border-amber-500/70 bg-[#080c15]/93";
  }
  return "border-slate-500/75 bg-[#080c15]/93";
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function SpatialHudCanvas({ snapshot }: { snapshot: OverlaySnapshot | null }) {
  if (!snapshot) {
    return <div className="pointer-events-none h-screen w-screen overflow-hidden" />;
  }

  const { state, calibration, debugBoxes, pinnedComp, boardGuide = true } = snapshot;
  const activeBuys = state.shop.filter((s) => s.shouldBuy);
  const positioning = state.board?.positioning;
  const showGhostHexes =
    Boolean(boardGuide && pinnedComp && positioning && state.augments.length === 0);

  return (
    <div
      aria-label="TFT Spatial HUD"
      className="pointer-events-none relative h-screen w-screen overflow-hidden select-none"
    >
      {/* Ghost Hex Board Positioning Markers (hidden while 3-Augment modal is open) */}
      {showGhostHexes &&
        positioning?.markers.map((marker: TargetHexMarker) => {
          const pos = boardHexOverlayStyle(marker.boardIndex, calibration);
          return (
            <div
              key={`hex-${marker.boardIndex}`}
              data-spatial-hex={marker.boardIndex}
              style={pos}
              className={`absolute -translate-x-1/2 flex items-center gap-1 rounded-full border px-1.5 py-0.5 backdrop-blur-sm ${
                marker.occupied
                  ? "border-emerald-400/75 bg-emerald-950/75 text-emerald-200 opacity-75"
                  : marker.isCarry
                    ? "border-amber-300 bg-[#080c15]/92 text-amber-100 shadow-[0_0_14px_rgba(200,155,60,0.45)]"
                    : "border-cyan-400/75 bg-[#080c15]/88 text-cyan-100"
              }`}
            >
              <AssetIcon
                src={marker.iconUrl}
                name={marker.name}
                cost={marker.cost}
                size="xs"
                rounded="full"
              />
              <span className="max-w-16 truncate text-[10px] font-bold">
                {marker.occupied ? "OK" : marker.name}
              </span>
            </div>
          );
        })}

      {/* 3 In-Game Augment Cards — anchored strictly below each augment title crop */}
      {state.augments.map((aug: AugmentChoiceState) => {
        const slotRect = calibration.augmentSlots[aug.slot];
        if (!slotRect) return null;
        const pos = augmentOverlayStyle(slotRect, calibration);
        const title = aug.matchedAugment || aug.rawText || "--";
        return (
          <div
            key={`aug-${aug.slot}`}
            data-spatial-augment={aug.slot}
            style={pos}
            className={`absolute rounded-lg border px-3 py-2 text-left backdrop-blur-md ${rarityFrame(
              aug.rarity,
              aug.recommended,
            )}`}
          >
            <div className="flex items-center justify-between gap-2">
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
                        className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-extrabold ${
                          TIER_BADGE[aug.tier] ?? "border-slate-500 text-slate-200"
                        }`}
                      >
                        {aug.tier}
                      </span>
                    )}
                    <span className="truncate text-[12px] font-bold text-amber-50">
                      {title}
                    </span>
                  </div>
                  <div className="truncate text-[10px] font-semibold text-cyan-300">
                    {aug.reason || (aug.rarity ? `Bậc ${aug.rarity}` : "Đã nhận diện")}
                  </div>
                </div>
              </div>
              {aug.recommended && (
                <span className="shrink-0 rounded border border-amber-300/70 bg-amber-400/25 px-1.5 py-0.5 text-[10px] font-extrabold tracking-wider text-amber-100">
                  NÊN CHỌN
                </span>
              )}
            </div>

            {aug.description && (
              <p className="mt-1.5 line-clamp-2 border-t border-slate-700/70 pt-1 text-[11px] leading-snug text-slate-200">
                {aug.description.replace(/\n+/g, " · ")}
              </p>
            )}
            {pinnedComp && (
              <div className="mt-1 truncate text-[10px] text-amber-200/80">
                Bài ghim: {pinnedComp.title}
              </div>
            )}
          </div>
        );
      })}

      {/* 5 In-Game Shop Buy Highlights — anchored above shop portrait cards */}
      {activeBuys.map((slot: ShopSlotState) => {
        const slotRect = calibration.shopSlots[slot.slot];
        if (!slotRect) return null;
        const pos = shopOverlayStyle(slotRect, calibration);
        const isCore = slot.highlightReason?.includes("chủ lực");
        const champName = slot.matchedChampion || slot.rawText || "--";
        return (
          <div
            key={`shop-${slot.slot}`}
            data-spatial-shop={slot.slot}
            style={pos}
            className={`absolute flex items-center gap-1.5 rounded-lg border px-2 py-1 text-left backdrop-blur-md ${
              isCore
                ? "border-amber-300 bg-[#080c15]/95 text-amber-100 shadow-[0_6px_20px_rgba(200,155,60,0.5)]"
                : "border-cyan-300 bg-[#080c15]/93 text-cyan-100 shadow-[0_6px_16px_rgba(10,200,185,0.4)]"
            }`}
          >
            <AssetIcon src={slot.iconUrl} name={champName} cost={slot.cost} size="sm" />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1 text-[11px] font-extrabold">
                <span className="text-amber-300">MUA</span>
                <span className="truncate">{champName}</span>
              </div>
              <div className="truncate text-[9px] text-slate-300">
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
            { r: calibration.stage, label: "VÒNG", color: "outline-sky-400 text-sky-300" },
            { r: calibration.gold, label: "VÀNG", color: "outline-amber-400 text-amber-300" },
            { r: calibration.level, label: "CẤP", color: "outline-indigo-400 text-indigo-300" },
            ...(calibration.traitPanel
              ? [{ r: calibration.traitPanel, label: "TỘC/HỆ", color: "outline-cyan-400 text-cyan-300" }]
              : []),
            ...(calibration.inspectPanel
              ? [{ r: calibration.inspectPanel, label: "SOI TƯỚNG", color: "outline-rose-400 text-rose-300" }]
              : []),
            ...calibration.augmentSlots.map((r, i) => ({
              r,
              label: `LÕI ${i + 1}`,
              color: "outline-fuchsia-400 text-fuchsia-300",
            })),
            ...calibration.shopSlots.map((r, i) => ({
              r,
              label: `SHOP ${i + 1}`,
              color: "outline-emerald-400 text-emerald-300",
            })),
            ...Array.from({ length: 28 }, (_, i) => ({
              r: calibration.boardHexes?.[i] ?? defaultBoardHexRect(i),
              label: `H${i + 1}`,
              color: "outline-amber-400/55 text-amber-200/80",
            })),
          ].map((box, idx) => {
            const adj = adjustNormalizedRect(box.r, calibration);
            return (
              <div
                key={`dbg-${idx}`}
                style={rectToPercentStyle(adj)}
                className={`absolute bg-transparent outline-1 outline-offset-1 ${box.color}`}
              >
                <span className="absolute -top-3.5 left-0 rounded bg-slate-950/90 px-1 text-[8px] font-bold">
                  {box.label}
                </span>
              </div>
            );
          })}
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
        const snap = await invoke<OverlaySnapshot>("get_snapshot");
        if (disposed) return;
        setSnapshot(snap);
        unlisten = await listen<OverlaySnapshot>("overlay:snapshot", (ev) => {
          setSnapshot(ev.payload);
        });
        if (disposed) unlisten();
      } catch {
        // Spatial HUD stays silent on IPC startup race.
      }
    })();

    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, []);

  return <SpatialHudCanvas snapshot={snapshot} />;
}
