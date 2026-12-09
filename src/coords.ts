import type { HudCalibration, NormalizedRect, ResolvedLayout } from "./types";

export type HudAnchor = "center" | "left" | "right";

function clamp(v: number, min: number, max: number): number {
  return Math.min(Math.max(v, min), max);
}

/**
 * Mirrors `crates/tft-core/src/coords.rs:NormalizedRect::adjusted` so spatial
 * HUD anchors align pixel-for-pixel with the backend OCR crop regions.
 */
export function adjustNormalizedRect(
  rect: NormalizedRect,
  cal: HudCalibration,
): NormalizedRect {
  const scaleX = Number.isFinite(cal.scaleX) && cal.scaleX > 0 ? cal.scaleX : 1;
  const scaleY = Number.isFinite(cal.scaleY) && cal.scaleY > 0 ? cal.scaleY : 1;
  const offsetX = Number.isFinite(cal.offsetX) ? cal.offsetX : 0;
  const offsetY = Number.isFinite(cal.offsetY) ? cal.offsetY : 0;

  const w = clamp(rect.w * scaleX, 0.01, 1);
  const h = clamp(rect.h * scaleY, 0.01, 1);
  const x = clamp(0.5 + (rect.x - 0.5) * scaleX + offsetX, 0, 1 - w);
  const y = clamp(0.5 + (rect.y - 0.5) * scaleY + offsetY, 0, 1 - h);
  return { x, y, w, h };
}

/**
 * Mirrors `crates/tft-core/src/coords.rs:NormalizedRect::to_pixel_rect_anchored`
 * using TFT's linear height-scaled HUD layout (`scale = winH / 1080`).
 */
export function projectAnchoredRect(
  rect: NormalizedRect,
  cal: HudCalibration,
  windowSize?: [number, number] | null,
  anchor: HudAnchor = "center",
): NormalizedRect {
  const adj = adjustNormalizedRect(rect, cal);
  if (!windowSize || windowSize[0] < 16 || windowSize[1] < 16) {
    return adj;
  }
  const [winW, winH] = windowSize;
  const scale = winH / 1080;
  const wPx = adj.w * 1920 * scale;
  const xPx =
    anchor === "left"
      ? adj.x * 1920 * scale
      : anchor === "right"
        ? winW - (1 - adj.x) * 1920 * scale
        : winW * 0.5 + (adj.x * 1920 - 960) * scale;
  const w = clamp(wPx / winW, 0.01, 1);
  const x = clamp(xPx / winW, 0, 1 - w);
  return { x, y: adj.y, w, h: adj.h };
}

export function rectToPercentStyle(rect: NormalizedRect): {
  left: string;
  top: string;
  width: string;
  height: string;
} {
  return {
    left: `${(rect.x * 100).toFixed(3)}%`,
    top: `${(rect.y * 100).toFixed(3)}%`,
    width: `${(rect.w * 100).toFixed(3)}%`,
    height: `${(rect.h * 100).toFixed(3)}%`,
  };
}

/**
 * Places the spatial Augment advisor card strictly BELOW the OCR title box
 * (`augmentSlots[slot]`) so Win32 `BitBlt` never captures our own overlay text
 * inside the OCR crop region on subsequent frames.
 */
export function augmentOverlayStyle(
  titleRect: NormalizedRect,
  cal: HudCalibration,
  windowSize?: [number, number] | null,
  alreadyResolved = false,
): { left: string; top: string; width: string } {
  const adj = alreadyResolved
    ? titleRect
    : projectAnchoredRect(titleRect, cal, windowSize, "center");
  const width = clamp(adj.w + 0.036, 0.12, 0.24);
  const left = clamp(adj.x - (width - adj.w) / 2, 0.01, 0.99 - width);
  const top = clamp(adj.y + adj.h + 0.008, 0.05, 0.88);
  return {
    left: `${(left * 100).toFixed(3)}%`,
    top: `${(top * 100).toFixed(3)}%`,
    width: `${(width * 100).toFixed(3)}%`,
  };
}

/**
 * Places the Shop buy badge strictly ABOVE the champion portrait card
 * (`shopSlots[slot]` is the bottom nameplate `y = 1039..1068` on 1080p), keeping
 * the nameplate OCR crop completely unobstructed.
 */
export function shopOverlayStyle(
  nameplateRect: NormalizedRect,
  cal: HudCalibration,
  windowSize?: [number, number] | null,
  alreadyResolved = false,
): { left: string; top: string; width: string } {
  const adj = alreadyResolved
    ? nameplateRect
    : projectAnchoredRect(nameplateRect, cal, windowSize, "center");
  const width = clamp(adj.w + 0.016, 0.06, 0.14);
  const left = clamp(adj.x - (width - adj.w) / 2, 0.01, 0.99 - width);
  const top = clamp(adj.y - 0.168, 0.5, Math.max(0.5, adj.y - 0.035));
  return {
    left: `${(left * 100).toFixed(3)}%`,
    top: `${(top * 100).toFixed(3)}%`,
    width: `${(width * 100).toFixed(3)}%`,
  };
}

export function defaultInspectPanelRect(): NormalizedRect {
  return {
    x: 1680 / 1920,
    y: 188 / 1080,
    w: 224 / 1920,
    h: 596 / 1080,
  };
}

export function defaultUnitInspectPanelRect(): NormalizedRect {
  return {
    x: 1460 / 1920,
    y: 210 / 1080,
    w: 208 / 1920,
    h: 420 / 1080,
  };
}

export function defaultItemBenchSlotRect(index: number): NormalizedRect {
  return {
    x: (314 - index * 5.5) / 1920,
    y: (548 + index * 26) / 1080,
    w: 36 / 1920,
    h: 24 / 1080,
  };
}

export function defaultBoardHexRect(index: number): NormalizedRect {
  const row = Math.floor(index / 7);
  const col = index % 7;
  const stagger = row % 2 === 1 ? 58 : 0;
  return {
    x: (532 + col * 116 + stagger) / 1920,
    y: (342 + row * 78) / 1080,
    w: 86 / 1920,
    h: 58 / 1080,
  };
}

/**
 * Places Ghost Hex positioning markers at the lower base of each arena hex
 * strictly BELOW the upper HP/star-bar CV scan box (`boardHexes[index]`) so
 * `BitBlt` healthbar detection is never occluded by our own marker.
 */
export function boardHexOverlayStyle(
  index: number,
  cal: HudCalibration,
  windowSize?: [number, number] | null,
  resolvedLayout?: ResolvedLayout | null,
): { left: string; top: string } {
  const resolvedHex = resolvedLayout?.boardHexes?.[index];
  const adj = resolvedHex
    ? resolvedHex
    : projectAnchoredRect(
        cal.boardHexes?.[index] ?? defaultBoardHexRect(index),
        cal,
        windowSize,
        "center",
      );
  const cx = clamp(adj.x + adj.w / 2, 0.04, 0.96);
  const top = clamp(adj.y + adj.h + 0.003, 0.1, 0.92);
  return {
    left: `${(cx * 100).toFixed(3)}%`,
    top: `${(top * 100).toFixed(3)}%`,
  };
}
