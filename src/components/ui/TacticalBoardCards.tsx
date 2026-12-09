import {
  AlertTriangle,
  ArrowUpCircle,
  Coins,
  RefreshCw,
  Repeat,
  ShieldAlert,
  Sparkles,
  Swords,
} from "lucide-react";
import {
  UNKNOWN_DISPLAY,
  type DataStatus,
  type DecisionAction,
  type DecisionPriority,
  type DecisionRecommendation,
} from "../../lib/dataState";
import AssetIcon, { costBarClass } from "./AssetIcon";
import type { ChampionTileItem } from "./GameCards";
import { DataStatusBadge } from "./StatusPrimitives";

export interface OpponentRowProps {
  slotLabel?: string;
  name: string;
  hp: number | null;
  level: number | null;
  traits?: string[];
  contested?: boolean;
  note?: string;
  status: DataStatus;
  onToggleContest?: () => void;
  className?: string;
}

export function OpponentRow({
  slotLabel, name, hp, level, traits = [], contested = false, note, status, onToggleContest, className = "",
}: OpponentRowProps) {
  return (
    <div
      className={`flex flex-wrap items-center justify-between gap-2 rounded-[4px] border px-2.5 py-2 ${
        contested ? "border-[#E6B3BC] border-l-[3px] border-l-[#B82035] bg-white" : "border-[#DEDADD] bg-white"
      } ${className}`}
    >
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          {slotLabel && <span className="ctrl-num text-[11px] font-semibold text-[#5A555C]">{slotLabel}</span>}
          <span className="truncate text-[13px] font-semibold text-[#191719]">{name}</span>
          <DataStatusBadge status={status} compact />
        </div>
        <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[11px] text-[#5A555C]">
          {traits.length > 0 ? (
            traits.map((tr) => (
              <span key={tr} className="rounded-[2px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-medium text-[#29262A]">
                {tr}
              </span>
            ))
          ) : (
            <span>Tộc/hệ: {UNKNOWN_DISPLAY}</span>
          )}
          {note && <span className="truncate text-[#29262A]">· {note}</span>}
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-3">
        <div className="text-right">
          <div className="text-[11px] font-medium uppercase text-[#5A555C]">Cấp</div>
          <div className="ctrl-num text-[12px] font-bold text-[#191719]">{level ?? UNKNOWN_DISPLAY}</div>
        </div>
        <div className="text-right">
          <div className="text-[11px] font-medium uppercase text-[#5A555C]">Máu</div>
          <div className="ctrl-num text-[12px] font-bold text-[#191719]">{hp ?? UNKNOWN_DISPLAY}</div>
        </div>
        {onToggleContest ? (
          <button
            type="button"
            onClick={onToggleContest}
            aria-pressed={contested}
            className={`inline-flex min-h-[28px] items-center gap-1 rounded-[4px] border px-2 py-1 text-[11px] font-semibold ${
              contested
                ? "border-[#B82035] bg-[#B82035] text-white"
                : "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A] hover:border-[#191719]"
            }`}
          >
            <AlertTriangle size={12} aria-hidden="true" />
            <span>{contested ? "Trùng bài" : "Đánh dấu"}</span>
          </button>
        ) : (
          contested && (
            <span className="inline-flex items-center gap-1 rounded-[4px] border border-[#E6B3BC] bg-[#FBEAEC] px-2 py-1 text-[11px] font-semibold text-[#821629]">
              <AlertTriangle size={12} aria-hidden="true" />
              <span>Trùng bài</span>
            </span>
          )
        )}
      </div>
    </div>
  );
}

export interface BoardHexCellProps {
  index: number;
  championName?: string | null;
  iconUrl?: string | null;
  cost?: number | null;
  stars?: number;
  items?: ChampionTileItem[];
  role?: string | null;
  occupied?: boolean;
  isGhostTarget?: boolean;
  isCarry?: boolean;
  misplaced?: boolean;
  selected?: boolean;
  onClick?: () => void;
  className?: string;
}

export function BoardHexCell({
  index, championName, iconUrl, cost, stars = 0, items = [], role,
  occupied = false, isGhostTarget = false, isCarry = false, misplaced = false, selected = false,
  onClick, className = "",
}: BoardHexCellProps) {
  const row = Math.floor(index / 7) + 1;
  const col = (index % 7) + 1;
  const hasUnit = Boolean(championName || occupied);

  const ariaLabel = championName
    ? `Hàng ${row}, ô ${col}: ${championName}${stars > 0 ? ` ${stars} sao` : ""}${isGhostTarget && !occupied ? " (vị trí gợi ý)" : ""}`
    : occupied
      ? `Hàng ${row}, ô ${col}: có tướng${stars > 0 ? ` ${stars} sao` : ""} (chưa rõ tên)`
      : `Hàng ${row}, ô ${col}: ô trống`;

  const stateClass = selected
    ? "border-[#B82035] bg-[#FBEAEC] ring-1 ring-[#B82035]"
    : misplaced
      ? "border-[#C23838] bg-[#FDECEC]"
      : isGhostTarget && !occupied
        ? isCarry
          ? "border-dashed border-[#B82035] bg-[#FBEAEC]/55"
          : "border-dashed border-[#52779B] bg-[#EDF3F8]/70"
        : hasUnit
          ? "border-[#191719] bg-white"
          : "border-[#DEDADD] bg-[#EFEEEC]/75 hover:border-[#5A555C]";

  const Tag = onClick ? "button" : "div";

  return (
    <Tag
      type={onClick ? "button" : undefined}
      onClick={onClick}
      aria-label={ariaLabel}
      title={ariaLabel}
      className={`relative flex min-h-[46px] flex-col items-center justify-center rounded-[4px] border p-1 text-center transition-colors ${stateClass} ${onClick ? "cursor-pointer" : ""} ${className}`}
    >
      {cost != null && hasUnit && (
        <span aria-hidden="true" className={`absolute inset-x-0 top-0 h-[2px] ${costBarClass(cost)}`} />
      )}
      {championName ? (
        <>
          <AssetIcon src={iconUrl} name={championName} cost={cost} size="sm" className={isGhostTarget && !occupied ? "opacity-75" : ""} />
          <span className="mt-0.5 w-full truncate text-[11px] font-semibold leading-tight text-[#191719]">
            {championName}
          </span>
        </>
      ) : occupied ? (
        <span className="ctrl-num text-[11px] font-bold text-[#191719]">
          {stars > 0 ? `${stars}★` : "Ô có tướng"}
        </span>
      ) : (
        <span className="ctrl-num text-[11px] font-medium text-[#5A555C]">H{row}-{col}</span>
      )}
      {stars > 0 && championName && (
        <span aria-hidden="true" className="ctrl-num absolute right-0.5 top-0.5 rounded-[2px] bg-[#191719] px-1 text-[11px] font-bold leading-none text-white">
          {stars}★
        </span>
      )}
      {(role || isCarry) && (
        <span className="absolute left-0.5 top-0.5 rounded-[2px] bg-[#B82035] px-1 text-[11px] font-bold leading-none text-white">
          {role ?? "C"}
        </span>
      )}
      {items.length > 0 && (
        <span className="mt-0.5 flex items-center justify-center gap-0.5">
          {items.slice(0, 3).map((it, idx) => (
            <AssetIcon key={`${it.id}-${idx}`} src={it.iconUrl} name={it.name} size="xs" rounded="sm" />
          ))}
        </span>
      )}
    </Tag>
  );
}

const ACTION_META: Record<DecisionAction, { label: string; icon: typeof Coins }> = {
  Roll: { label: "Roll", icon: RefreshCw },
  "Level up": { label: "Lên cấp", icon: ArrowUpCircle },
  "Save gold": { label: "Giữ vàng", icon: Coins },
  Stabilize: { label: "Ổn định", icon: ShieldAlert },
  Pivot: { label: "Xoay bài", icon: Repeat },
  Contest: { label: "Tranh bài", icon: Swords },
};

const PRIORITY_STYLE: Record<DecisionPriority, { label: string; cls: string }> = {
  high: { label: "Ưu tiên cao", cls: "border-[#B82035] bg-[#B82035] text-white" },
  medium: { label: "Ưu tiên vừa", cls: "border-[#191719] bg-[#191719] text-white" },
  low: { label: "Tham khảo", cls: "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]" },
};

export interface RecommendationCardProps {
  recommendation: DecisionRecommendation;
  className?: string;
}

export function RecommendationCard({ recommendation, className = "" }: RecommendationCardProps) {
  const actionCfg = ACTION_META[recommendation.action];
  const ActionIcon = actionCfg.icon;
  const prio = PRIORITY_STYLE[recommendation.priority];

  return (
    <article
      data-recommendation-id={recommendation.id}
      className={`rounded-[4px] border bg-white p-3 text-left ${
        recommendation.priority === "high" ? "border-[#E6B3BC] border-l-[3px] border-l-[#B82035]" : "border-[#DEDADD]"
      } ${className}`}
    >
      <div className="flex flex-wrap items-center justify-between gap-1.5">
        <div className="flex items-center gap-1.5">
          <span className={`inline-flex items-center gap-1 rounded-[2px] border px-1.5 py-0.5 text-[11px] font-bold leading-none ${prio.cls}`}>
            <ActionIcon size={12} aria-hidden="true" />
            <span>{actionCfg.label}</span>
          </span>
          <span className="text-[11px] font-semibold text-[#5A555C]">{prio.label}</span>
        </div>
        <DataStatusBadge status={recommendation.status} compact />
      </div>

      <h3 className="mt-2 text-[14px] font-semibold leading-snug text-[#191719]">{recommendation.title}</h3>
      <p className="mt-1 text-[13px] leading-snug text-[#29262A]">{recommendation.reasoning}</p>

      {recommendation.supportingData.length > 0 && (
        <div className="mt-2.5 border-t border-[#DEDADD] pt-2">
          <div className="text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">Dữ liệu hỗ trợ</div>
          <dl className="mt-1 grid grid-cols-2 gap-1.5">
            {recommendation.supportingData.map((item, idx) => (
              <div key={`${item.label}-${idx}`} className="rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] px-2 py-1">
                <dt className="text-[11px] font-medium text-[#5A555C]">{item.label}</dt>
                <dd className="ctrl-num mt-0.5 truncate text-[12px] font-semibold text-[#191719]">{item.value}</dd>
              </div>
            ))}
          </dl>
        </div>
      )}

      {recommendation.changeConditions.length > 0 && (
        <div className="mt-2.5 border-t border-[#DEDADD] pt-2">
          <div className="text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">Điều kiện thay đổi quyết định</div>
          <ul className="mt-1 list-disc space-y-0.5 pl-4 text-[12px] text-[#29262A]">
            {recommendation.changeConditions.map((cond, idx) => (
              <li key={idx}>{cond}</li>
            ))}
          </ul>
        </div>
      )}

      <div className="mt-2.5 flex items-start gap-1.5 rounded-[4px] bg-[#EFEEEC] px-2 py-1.5 text-[11px] text-[#5A555C]">
        <Sparkles size={12} aria-hidden="true" className="mt-0.5 shrink-0 text-[#29262A]" />
        <span>{recommendation.confidenceNote}</span>
      </div>
    </article>
  );
}
