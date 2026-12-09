import { Check, Star } from "lucide-react";
import { UNKNOWN_DISPLAY, type DataStatus } from "../../lib/dataState";
import AssetIcon, { TIER_BADGE, costBarClass } from "./AssetIcon";
import { DataStatusBadge, Tooltip } from "./StatusPrimitives";

export interface TraitBadgeProps {
  name: string;
  iconUrl?: string | null;
  count?: number | null;
  breakpoints?: number[];
  activeTierIndex?: number;
  active?: boolean;
  status?: DataStatus;
  className?: string;
}

export function TraitBadge({
  name, iconUrl, count, breakpoints = [], activeTierIndex, active, status, className = "",
}: TraitBadgeProps) {
  const tierIdx =
    activeTierIndex !== undefined
      ? activeTierIndex
      : count != null && breakpoints.length > 0
        ? breakpoints.reduce((acc, bp, idx) => (count >= bp ? idx : acc), -1)
        : active ? 0 : -1;
  const isActive = active ?? tierIdx >= 0;
  const isHighTier = tierIdx >= 2;
  const nextBp = count != null ? breakpoints.find((bp) => bp > count) ?? null : breakpoints[0] ?? null;

  const tone = isHighTier
    ? "border-[#B82035] bg-[#FBEAEC] text-[#821629]"
    : isActive
      ? "border-[#191719] bg-[#191719] text-white"
      : "border-[#DEDADD] bg-[#EFEEEC] text-[#29262A]";

  const bpText = breakpoints.length > 0 ? `Mốc: ${breakpoints.join("/")}` : undefined;

  return (
    <span
      title={bpText ? `${name} (${bpText})` : name}
      className={`inline-flex items-center gap-1.5 rounded-[4px] border px-2 py-1 text-[11px] font-semibold leading-none ${tone} ${className}`}
    >
      <AssetIcon src={iconUrl} name={name} size="xs" rounded="sm" />
      <span className="max-w-[110px] truncate">{name}</span>
      <span className="ctrl-num font-bold">
        {count === null || count === undefined ? UNKNOWN_DISPLAY : count}
        {nextBp !== null && count !== null && count !== undefined ? `/${nextBp}` : ""}
      </span>
      {status && status !== "recognized" && status !== "demo" && (
        <span className="sr-only">({status})</span>
      )}
    </span>
  );
}

export interface ChampionTileItem {
  id: string;
  name: string;
  iconUrl?: string | null;
}

export interface ChampionTileProps {
  name: string;
  iconUrl?: string | null;
  cost?: number | null;
  stars?: number;
  items?: ChampionTileItem[];
  role?: string | null;
  subtitle?: string | null;
  selected?: boolean;
  onClick?: () => void;
  className?: string;
}

export function ChampionTile({
  name, iconUrl, cost, stars, items = [], role, subtitle, selected = false, onClick, className = "",
}: ChampionTileProps) {
  const Tag = onClick ? "button" : "div";
  const starCount = stars && stars > 0 ? Math.min(stars, 4) : 0;

  return (
    <Tag
      type={onClick ? "button" : undefined}
      onClick={onClick}
      className={`relative flex min-h-[32px] items-center gap-2 overflow-hidden rounded-[4px] border px-2 py-1.5 text-left transition-colors ${
        selected ? "border-[#B82035] bg-[#FBEAEC]/50" : "border-[#DEDADD] bg-white hover:border-[#29262A]"
      } ${onClick ? "cursor-pointer" : ""} ${className}`}
    >
      <span aria-hidden="true" className={`absolute inset-y-0 left-0 w-[3px] ${costBarClass(cost)}`} />
      <AssetIcon src={iconUrl} name={name} cost={cost} size="md" className="ml-0.5" />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className="truncate text-[12px] font-semibold text-[#191719]">{name}</span>
          {starCount > 0 && (
            <span aria-label={`${starCount} sao`} className="ctrl-num shrink-0 text-[11px] font-bold text-[#7D5415]">
              {starCount}★
            </span>
          )}
          {role && (
            <span className="shrink-0 rounded-[2px] border border-[#E6B3BC] bg-[#FBEAEC] px-1 py-0.5 text-[11px] font-semibold leading-none text-[#821629]">
              {role}
            </span>
          )}
        </div>
        <div className="mt-0.5 flex items-center gap-1.5">
          {cost != null && <span className="ctrl-num text-[11px] font-medium text-[#5A555C]">{cost}v</span>}
          {subtitle && <span className="truncate text-[11px] text-[#5A555C]">{subtitle}</span>}
          {items.length > 0 && (
            <span className="ml-auto flex shrink-0 items-center gap-0.5">
              {items.slice(0, 3).map((it, idx) => (
                <AssetIcon key={`${it.id}-${idx}`} src={it.iconUrl} name={it.name} size="xs" rounded="sm" />
              ))}
            </span>
          )}
        </div>
      </div>
    </Tag>
  );
}

export interface ItemTileProps {
  name: string;
  iconUrl?: string | null;
  recipeNames?: string[];
  highlighted?: boolean;
  highlightLabel?: string;
  compact?: boolean;
  onClick?: () => void;
  className?: string;
}

export function ItemTile({
  name, iconUrl, recipeNames = [], highlighted = false, highlightLabel, compact = false, onClick, className = "",
}: ItemTileProps) {
  const recipeText = recipeNames.length > 0 ? recipeNames.join(" + ") : null;
  const Tag = onClick ? "button" : "div";

  const body = (
    <Tag
      type={onClick ? "button" : undefined}
      onClick={onClick}
      className={`inline-flex min-h-[28px] items-center gap-1.5 rounded-[4px] border px-2 py-1 text-left transition-colors ${
        highlighted
          ? "border-[#B82035] bg-[#FBEAEC]/60 text-[#191719]"
          : "border-[#DEDADD] bg-white text-[#191719] hover:border-[#29262A]"
      } ${onClick ? "cursor-pointer" : ""} ${className}`}
    >
      <AssetIcon src={iconUrl} name={name} cost={highlighted ? 5 : 3} size={compact ? "xs" : "sm"} rounded="sm" />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[12px] font-semibold leading-tight">{name}</span>
        {!compact && recipeText && <span className="block truncate text-[11px] text-[#5A555C]">{recipeText}</span>}
      </span>
      {highlightLabel && (
        <span className="shrink-0 rounded-[2px] bg-[#B82035] px-1 py-0.5 text-[11px] font-bold leading-none text-white">
          {highlightLabel}
        </span>
      )}
    </Tag>
  );

  return compact && recipeText ? <Tooltip content={`${name}: ${recipeText}`}>{body}</Tooltip> : body;
}

export interface AugmentCardProps {
  name: string | null;
  rawText?: string;
  iconUrl?: string | null;
  tier?: string | null;
  rarity?: string;
  description?: string;
  recommended?: boolean;
  reason?: string | null;
  status?: DataStatus;
  className?: string;
}

export function AugmentCard({
  name, rawText, iconUrl, tier, rarity, description, recommended = false, reason,
  status = name ? "recognized" : "missing", className = "",
}: AugmentCardProps) {
  const title = name || rawText || UNKNOWN_DISPLAY;

  return (
    <article
      className={`rounded-[4px] border bg-white p-2.5 text-left ${
        recommended ? "border-[#B82035] border-l-[3px]" : "border-[#DEDADD]"
      } ${className}`}
    >
      <div className="flex items-start justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <AssetIcon src={iconUrl} name={title} cost={recommended ? 5 : 3} size="md" rounded="sm" />
          <div className="min-w-0">
            <div className="flex items-center gap-1.5">
              {tier && (
                <span className={`shrink-0 rounded-[2px] border px-1 py-0.5 text-[11px] font-bold leading-none ${TIER_BADGE[tier] ?? "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]"}`}>
                  {tier}
                </span>
              )}
              <h4 className="truncate text-[13px] font-semibold text-[#191719]">{title}</h4>
            </div>
            <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px] text-[#5A555C]">
              {rarity && <span>Bậc {rarity}</span>}
              {reason && <span className="truncate font-medium text-[#29262A]">· {reason}</span>}
            </div>
          </div>
        </div>
        <div className="flex shrink-0 flex-col items-end gap-1">
          {recommended && (
            <span className="inline-flex items-center gap-1 rounded-[2px] bg-[#B82035] px-1.5 py-0.5 text-[11px] font-bold uppercase tracking-wide text-white">
              <Star size={10} aria-hidden="true" />
              <span>Nên chọn</span>
            </span>
          )}
          <DataStatusBadge status={status} compact />
        </div>
      </div>
      {description && (
        <p className="mt-2 border-t border-[#DEDADD] pt-1.5 text-[12px] leading-snug text-[#29262A]">
          {description.replace(/\n+/g, " · ")}
        </p>
      )}
    </article>
  );
}

export interface ShopSlotCardProps {
  slot: number;
  name: string | null;
  rawText?: string;
  iconUrl?: string | null;
  cost?: number | null;
  traits?: string[];
  shouldBuy?: boolean;
  highlightReason?: string | null;
  status?: DataStatus;
  className?: string;
}

export function ShopSlotCard({
  slot, name, rawText, iconUrl, cost, traits = [], shouldBuy = false, highlightReason,
  status = name ? "recognized" : "missing", className = "",
}: ShopSlotCardProps) {
  const label = name || rawText || UNKNOWN_DISPLAY;
  const isMissing = !name && !rawText;

  return (
    <div
      data-shop-slot={slot}
      title={highlightReason ?? label}
      className={`relative flex flex-col justify-between overflow-hidden rounded-[4px] border p-2 text-left ${
        shouldBuy
          ? "border-[#B82035] bg-[#FBEAEC]/45"
          : isMissing
            ? "border-dashed border-[#C5BFC4] bg-[#EFEEEC]/70"
            : "border-[#DEDADD] bg-white"
      } ${className}`}
    >
      <span
        aria-hidden="true"
        className={`absolute inset-x-0 top-0 h-[3px] ${
          shouldBuy ? "bg-[#B82035]" : cost != null ? costBarClass(cost) : "bg-[#DEDADD]"
        }`}
      />
      <div className="flex items-center justify-between gap-1 pt-0.5">
        <span className="ctrl-num text-[11px] font-semibold text-[#5A555C]">#{slot + 1}</span>
        {shouldBuy ? (
          <span className="inline-flex items-center gap-0.5 rounded-[2px] bg-[#B82035] px-1.5 py-0.5 text-[11px] font-bold leading-none text-white">
            <Check size={10} aria-hidden="true" />
            <span>MUA</span>
          </span>
        ) : (
          <span className="ctrl-num text-[11px] font-semibold text-[#29262A]">
            {cost != null ? `${cost}v` : UNKNOWN_DISPLAY}
          </span>
        )}
      </div>
      <div className="mt-1.5 flex items-center gap-1.5">
        {name ? (
          <AssetIcon src={iconUrl} name={label} cost={cost} size="sm" />
        ) : (
          <span aria-hidden="true" className="flex h-5 w-5 shrink-0 items-center justify-center rounded-[4px] border border-[#C5BFC4] bg-[#EFEEEC] text-[11px] font-semibold text-[#5A555C]">
            {UNKNOWN_DISPLAY}
          </span>
        )}
        <span className={`min-w-0 flex-1 truncate text-[12px] font-semibold ${isMissing ? "text-[#5A555C]" : "text-[#191719]"}`}>
          {label}
        </span>
      </div>
      <div className="mt-1 truncate text-[11px] text-[#5A555C]">
        {highlightReason || (traits.length > 0 ? traits.slice(0, 2).join(" · ") : status === "uncertain" ? "OCR chưa khớp" : "Chờ quét")}
      </div>
    </div>
  );
}
