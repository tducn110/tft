import { Activity, Crosshair, Eye, RefreshCw, Wrench } from "lucide-react";
import { adjustNormalizedRect, defaultBoardHexRect, rectToPercentStyle } from "../../coords";
import type { HudCalibration, OcrDiagnostic } from "../../types";

export const WIDGET_LABELS = {
  stats: "Chỉ số trận",
  economy: "Kinh tế",
  odds: "Tỷ lệ shop",
  shop: "Tướng trong shop",
  augments: "Lõi nâng cấp",
} as const;

export type WidgetKey = keyof typeof WIDGET_LABELS;

export default function CalibrateTab({
  calibration,
  windowSize,
  debugBoxes,
  hidden,
  diag,
  syncing,
  setNumber,
  patch,
  onToggleWidget,
  onToggleDebugBoxes,
  onUpdateCal,
  onResetCal,
  onRunDiagnostic,
  onSaveSample,
  onSync,
}: {
  calibration: HudCalibration;
  windowSize: [number, number] | null;
  debugBoxes: boolean;
  hidden: WidgetKey[];
  diag: OcrDiagnostic | null;
  syncing: boolean;
  setNumber: number;
  patch: string;
  onToggleWidget: (w: WidgetKey) => void;
  onToggleDebugBoxes: () => void;
  onUpdateCal: (cal: HudCalibration) => void;
  onResetCal: () => void;
  onRunDiagnostic: () => void;
  onSaveSample?: () => void;
  onSync: () => void;
}) {
  return (
    <div className="space-y-2.5">
      <div className="hex-card-cyan flex items-center justify-between gap-2 rounded-lg p-2.5">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5 text-[11px] font-bold text-cyan-200">
            <Eye size={13} className="text-cyan-300" />
            <span>Khung căn chỉnh trực tiếp trên màn hình Game</span>
          </div>
          <p className="mt-0.5 text-[10px] text-slate-300">
            Vẽ khung dây vùng chụp OCR ngay trên cửa sổ Spatial HUD để căn khớp từng pixel.
          </p>
        </div>
        <button
          onClick={onToggleDebugBoxes}
          className={`shrink-0 rounded border px-2.5 py-1 text-[10px] font-bold ${
            debugBoxes
              ? "border-amber-300 bg-amber-500/25 text-amber-100"
              : "border-cyan-400/50 bg-cyan-500/15 text-cyan-100 hover:bg-cyan-500/30"
          }`}
        >
          {debugBoxes ? "Đang bật khung" : "Hiện khung"}
        </button>
      </div>

      <fieldset className="hex-card rounded-lg px-2.5 py-2 text-[11px] text-slate-200">
        <legend className="px-1 font-bold text-amber-300">Hiển thị trên HUD</legend>
        <div className="grid grid-cols-2 gap-1.5">
          {(Object.keys(WIDGET_LABELS) as WidgetKey[]).map((widget) => (
            <label key={widget} className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={!hidden.includes(widget)}
                onChange={() => onToggleWidget(widget)}
                className="accent-amber-400"
              />
              <span>{WIDGET_LABELS[widget]}</span>
            </label>
          ))}
        </div>
      </fieldset>

      <div className="hex-card rounded-lg p-2.5">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 text-[11px] font-bold text-slate-100">
            <Crosshair size={13} className="text-amber-300" />
            Căn chỉnh vùng OCR (16:9 chuẩn hóa)
          </span>
          <button
            onClick={onResetCal}
            className="rounded border border-slate-700 bg-slate-900 px-2 py-0.5 text-[10px] text-slate-200 hover:border-amber-400/60"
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
            onChange={(v) => onUpdateCal({ ...calibration, offsetX: v })}
          />
          <CalSlider
            label={`Dịch dọc Y (${(calibration.offsetY * 100).toFixed(1)}%)`}
            value={calibration.offsetY}
            min={-0.08}
            max={0.08}
            step={0.002}
            onChange={(v) => onUpdateCal({ ...calibration, offsetY: v })}
          />
          <CalSlider
            label={`Co giãn X (${calibration.scaleX.toFixed(2)}x)`}
            value={calibration.scaleX}
            min={0.85}
            max={1.15}
            step={0.01}
            onChange={(v) => onUpdateCal({ ...calibration, scaleX: v })}
          />
          <CalSlider
            label={`Co giãn Y (${calibration.scaleY.toFixed(2)}x)`}
            value={calibration.scaleY}
            min={0.85}
            max={1.15}
            step={0.01}
            onChange={(v) => onUpdateCal({ ...calibration, scaleY: v })}
          />
        </div>

        <div className="mt-2.5">
          <div className="mb-1 flex items-center justify-between text-[10px] text-slate-400">
            <span>Bản đồ vùng chụp TFT:</span>
            <span>{windowSize ? `${windowSize[0]}×${windowSize[1]}` : "1920×1080"}</span>
          </div>
          <div className="relative aspect-video w-full overflow-hidden rounded border border-slate-700 bg-slate-950">
            {[
              { r: calibration.stage, label: "Vòng", color: "border-sky-400 bg-sky-400/20" },
              { r: calibration.gold, label: "Vàng", color: "border-amber-400 bg-amber-400/20" },
              { r: calibration.level, label: "Cấp", color: "border-indigo-400 bg-indigo-400/20" },
              ...(calibration.traitPanel
                ? [{ r: calibration.traitPanel, label: "Hệ", color: "border-cyan-400 bg-cyan-400/15" }]
                : []),
              ...(calibration.inspectPanel
                ? [{ r: calibration.inspectPanel, label: "Soi", color: "border-rose-400 bg-rose-400/15" }]
                : []),
              ...Array.from({ length: 28 }, (_, i) => ({
                r: calibration.boardHexes?.[i] ?? defaultBoardHexRect(i),
                label: "",
                color: "border-amber-400/35 bg-amber-400/5",
              })),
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
              const adj = adjustNormalizedRect(box.r, calibration);
              return (
                <div
                  key={idx}
                  style={rectToPercentStyle(adj)}
                  className={`absolute flex items-center justify-center border text-[7px] font-bold text-white ${box.color}`}
                >
                  {box.label}
                </div>
              );
            })}
          </div>
        </div>
      </div>

      <div className="hex-card rounded-lg p-2.5 text-[11px]">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 font-bold text-slate-100">
            <Activity size={12} className="text-emerald-400" />
            Kiểm tra OCR trực tiếp
          </span>
          <div className="flex items-center gap-1">
            {onSaveSample && (
              <button
                onClick={onSaveSample}
                title="Lưu ảnh PNG khung hình TFT hiện tại vào thư mục dữ liệu máy để căn chỉnh"
                className="rounded border border-slate-700 bg-slate-900 px-2 py-0.5 text-[10px] font-semibold text-slate-200 hover:border-amber-400/60"
              >
                Lưu ảnh mẫu
              </button>
            )}
            <button
              onClick={onRunDiagnostic}
              className="rounded border border-emerald-400/50 bg-emerald-500/20 px-2 py-0.5 text-[10px] font-semibold text-emerald-200 hover:bg-emerald-500/30"
            >
              Chụp & đọc thử
            </button>
          </div>
        </div>
        {diag && (
          <div className="mt-2 space-y-1 rounded border border-slate-800 bg-slate-950 p-2 text-[10px] text-slate-300">
            <div className="font-semibold text-amber-300">{diag.message}</div>
            {diag.windowFound && (
              <>
                <div>
                  Vòng: {diag.stageText} · Vàng: {diag.goldText} · Cấp: {diag.levelText} (
                  {diag.latencyMs}ms)
                </div>
                <div>Shop raw: {diag.shopTexts.join(" | ")}</div>
                <div>Lõi raw: {diag.augmentTexts.join(" | ")}</div>
                <div>
                  Bàn cờ CV: {diag.boardHexCount ?? 0} ô sân · {diag.benchCount ?? 0} ô hàng chờ
                </div>
                {diag.traitText && <div>Tộc/Hệ OCR: {diag.traitText}</div>}
                {diag.inspectText && <div>Tướng đang soi: {diag.inspectText}</div>}
              </>
            )}
          </div>
        )}
      </div>

      <div className="hex-card rounded-lg p-2.5 text-[10px] text-slate-300">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 text-[11px] font-bold text-amber-200">
            <Wrench size={12} className="text-amber-300" />
            Set {setNumber} · Dữ liệu Riot {patch}
          </span>
          <button
            onClick={onSync}
            disabled={syncing}
            className="flex items-center gap-1 rounded border border-cyan-400/50 bg-cyan-500/20 px-2 py-0.5 font-semibold text-cyan-100 hover:bg-cyan-500/35 disabled:opacity-50"
          >
            <RefreshCw size={10} className={syncing ? "animate-spin" : ""} />
            {syncing ? "Đang tải..." : "Sync Patch"}
          </button>
        </div>
        <div className="mt-1.5 space-y-0.5 text-slate-400">
          <div>F9: Bật/Tắt xuyên chuột thanh Dock · Spatial HUD luôn xuyên chuột 100%</div>
          <div>Ctrl+Shift+T: Ẩn/Hiện đồng thời cả thanh Dock và Spatial HUD</div>
          <div>Chế độ hiển thị TFT khuyến nghị: Borderless hoặc Windowed</div>
        </div>
      </div>
    </div>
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
    <label className="flex flex-col gap-1 text-slate-200">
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
