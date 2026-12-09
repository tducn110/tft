import type { ReactNode } from "react";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  Clock,
  FlaskConical,
  HelpCircle,
  MinusCircle,
  PenLine,
} from "lucide-react";
import {
  DATA_STATUS_META,
  UNKNOWN_DISPLAY,
  type DataStatus,
} from "../../lib/dataState";

/* ==========================================================================
   DataStatusBadge — Explicit 7-state indicator (Icon + Label + Semantic Token)
   ========================================================================== */

const STATUS_STYLE: Record<
  DataStatus,
  { badge: string; icon: typeof CheckCircle2 }
> = {
  recognized: {
    badge: "border-[#BFD8C8] bg-[#EDF5F0] text-[#2C563D]",
    icon: CheckCircle2,
  },
  uncertain: {
    badge: "border-[#E4CFAB] bg-[#FAF3E6] text-[#7D5415]",
    icon: HelpCircle,
  },
  missing: {
    badge: "border-[#DEDADD] bg-[#EFEEEC] text-[#5A555C]",
    icon: MinusCircle,
  },
  stale: {
    badge: "border-[#E4CFAB] bg-[#FAF3E6] text-[#7D5415]",
    icon: Clock,
  },
  failed: {
    badge: "border-[#EAB9B9] bg-[#FDECEC] text-[#8F2222]",
    icon: AlertCircle,
  },
  manual: {
    badge: "border-[#C1D3E3] bg-[#EDF3F8] text-[#32506D]",
    icon: PenLine,
  },
  demo: {
    badge: "border-[#191719] bg-[#191719] text-white",
    icon: FlaskConical,
  },
};

export interface DataStatusBadgeProps {
  status: DataStatus;
  label?: string;
  compact?: boolean;
  title?: string;
  className?: string;
}

export function DataStatusBadge({
  status,
  label,
  compact = false,
  title,
  className = "",
}: DataStatusBadgeProps) {
  const meta = DATA_STATUS_META[status];
  const cfg = STATUS_STYLE[status];
  const Icon = cfg.icon;
  const displayLabel = label ?? (compact ? meta.shortLabel : meta.label);

  return (
    <span
      data-status={status}
      title={title ?? meta.description}
      className={`inline-flex shrink-0 items-center gap-1 rounded-[4px] border px-1.5 py-0.5 text-[11px] font-semibold leading-none ${cfg.badge} ${className}`}
    >
      <Icon size={12} aria-hidden="true" className="shrink-0" />
      <span>{displayLabel}</span>
    </span>
  );
}

/* ==========================================================================
   MetricTile — Tabular KPI tile with honest "--" missing state
   ========================================================================== */

export interface MetricTileProps {
  label: string;
  value: string | number | null | undefined;
  subtext?: string;
  status?: DataStatus;
  emphasis?: "default" | "accent" | "warning" | "error";
  className?: string;
}

const METRIC_EMPHASIS: Record<NonNullable<MetricTileProps["emphasis"]>, string> = {
  default: "border-[#DEDADD] bg-white",
  accent: "border-[#E6B3BC] border-l-[3px] border-l-[#B82035] bg-white",
  warning: "border-[#E4CFAB] border-l-[3px] border-l-[#B27B28] bg-white",
  error: "border-[#EAB9B9] border-l-[3px] border-l-[#C23838] bg-[#FDECEC]/45",
};

export function MetricTile({
  label,
  value,
  subtext,
  status,
  emphasis = "default",
  className = "",
}: MetricTileProps) {
  const isMissing = value === null || value === undefined || value === "";
  const formatted = isMissing ? UNKNOWN_DISPLAY : String(value);
  const resolvedStatus = status ?? (isMissing ? "missing" : undefined);

  return (
    <div
      className={`rounded-[4px] border px-2.5 py-2 ${METRIC_EMPHASIS[emphasis]} ${className}`}
    >
      <div className="flex items-center justify-between gap-1">
        <span className="text-[11px] font-semibold uppercase tracking-[0.04em] text-[#5A555C]">
          {label}
        </span>
        {resolvedStatus && resolvedStatus !== "recognized" && (
          <DataStatusBadge status={resolvedStatus} compact />
        )}
      </div>
      <div
        className={`ctrl-num mt-0.5 text-[18px] font-bold leading-tight ${
          isMissing ? "text-[#5A555C]" : "text-[#191719]"
        }`}
      >
        {formatted}
      </div>
      {subtext && (
        <div className="mt-0.5 truncate text-[11px] text-[#5A555C]">{subtext}</div>
      )}
    </div>
  );
}

/* ==========================================================================
   ControlTable — Dense tactical data table for Statistics workspace
   ========================================================================== */

export interface ControlTableColumn<T> {
  key: string;
  header: string;
  align?: "left" | "right" | "center";
  widthClass?: string;
  render: (row: T, index: number) => ReactNode;
}

export interface ControlTableProps<T> {
  columns: ControlTableColumn<T>[];
  rows: T[];
  rowKey: (row: T, index: number) => string;
  caption?: string;
  emptyMessage?: string;
  onRowClick?: (row: T) => void;
  className?: string;
}

export function ControlTable<T>({
  columns,
  rows,
  rowKey,
  caption,
  emptyMessage = "Không có dữ liệu hiển thị.",
  onRowClick,
  className = "",
}: ControlTableProps<T>) {
  if (rows.length === 0) {
    return <EmptyState title={emptyMessage} compact className={className} />;
  }

  return (
    <div
      className={`overflow-x-auto rounded-[4px] border border-[#DEDADD] bg-white ${className}`}
    >
      <table className="w-full border-collapse text-left text-[12px]">
        {caption && <caption className="sr-only">{caption}</caption>}
        <thead>
          <tr className="border-b border-[#DEDADD] bg-[#EFEEEC] text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">
            {columns.map((col) => (
              <th
                key={col.key}
                scope="col"
                className={`px-2.5 py-2 ${
                  col.align === "right"
                    ? "text-right"
                    : col.align === "center"
                      ? "text-center"
                      : "text-left"
                } ${col.widthClass ?? ""}`}
              >
                {col.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="divide-y divide-[#DEDADD]">
          {rows.map((row, idx) => (
            <tr
              key={rowKey(row, idx)}
              onClick={onRowClick ? () => onRowClick(row) : undefined}
              className={
                onRowClick
                  ? "cursor-pointer transition-colors hover:bg-[#F5F3F0]"
                  : "hover:bg-[#F5F3F0]/60"
              }
            >
              {columns.map((col) => (
                <td
                  key={col.key}
                  className={`px-2.5 py-2 text-[#191719] ${
                    col.align === "right"
                      ? "ctrl-num text-right"
                      : col.align === "center"
                        ? "ctrl-num text-center"
                        : "text-left"
                  }`}
                >
                  {col.render(row, idx)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/* ==========================================================================
   EmptyState & ErrorState
   ========================================================================== */

export interface EmptyStateProps {
  title: string;
  description?: string;
  status?: DataStatus;
  action?: ReactNode;
  compact?: boolean;
  className?: string;
}

export function EmptyState({
  title,
  description,
  status = "missing",
  action,
  compact = false,
  className = "",
}: EmptyStateProps) {
  return (
    <div
      className={`rounded-[4px] border border-dashed border-[#C5BFC4] bg-[#EFEEEC]/65 text-center ${
        compact ? "px-3 py-3" : "px-4 py-6"
      } ${className}`}
    >
      <div className="flex justify-center">
        <DataStatusBadge status={status} />
      </div>
      <div className="mt-2 text-[13px] font-semibold text-[#191719]">{title}</div>
      {description && (
        <p className="mx-auto mt-1 max-w-md text-[12px] text-[#5A555C]">
          {description}
        </p>
      )}
      {action && <div className="mt-3 flex justify-center">{action}</div>}
    </div>
  );
}

export interface ErrorStateProps {
  title: string;
  message: string;
  recoveryHint?: string;
  onRetry?: () => void;
  retryLabel?: string;
  className?: string;
}

export function ErrorState({
  title,
  message,
  recoveryHint,
  onRetry,
  retryLabel = "Thử lại",
  className = "",
}: ErrorStateProps) {
  return (
    <div
      role="alert"
      className={`rounded-[4px] border border-[#EAB9B9] border-l-[3px] border-l-[#C23838] bg-[#FDECEC] px-3 py-2.5 text-left ${className}`}
    >
      <div className="flex items-start gap-2">
        <AlertTriangle
          size={16}
          aria-hidden="true"
          className="mt-0.5 shrink-0 text-[#8F2222]"
        />
        <div className="min-w-0 flex-1">
          <div className="text-[13px] font-semibold text-[#8F2222]">{title}</div>
          <p className="mt-0.5 text-[12px] text-[#29262A]">{message}</p>
          {recoveryHint && (
            <p className="mt-1 text-[11px] text-[#5A555C]">{recoveryHint}</p>
          )}
          {onRetry && (
            <button
              type="button"
              onClick={onRetry}
              className="ctrl-btn mt-2 min-h-[28px] border-[#C23838] text-[#8F2222]"
            >
              {retryLabel}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

/* ==========================================================================
   Tooltip — Zero-dependency accessible CSS hover/focus tooltip
   ========================================================================== */

export interface TooltipProps {
  content: ReactNode;
  children: ReactNode;
  position?: "top" | "bottom";
  className?: string;
}

export function Tooltip({
  content,
  children,
  position = "top",
  className = "",
}: TooltipProps) {
  const posClass =
    position === "bottom"
      ? "top-full mt-1.5"
      : "bottom-full mb-1.5";

  return (
    <span className={`group relative inline-flex ${className}`}>
      {children}
      <span
        role="tooltip"
        className={`pointer-events-none invisible absolute left-1/2 z-40 w-max max-w-[240px] -translate-x-1/2 rounded-[4px] border border-[#191719] bg-[#191719] px-2 py-1 text-[11px] font-medium leading-snug text-white opacity-0 shadow-sm transition-opacity group-hover:visible group-hover:opacity-100 group-focus-within:visible group-focus-within:opacity-100 ${posClass}`}
      >
        {content}
      </span>
    </span>
  );
}
