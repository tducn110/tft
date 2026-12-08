export function costBorderClass(cost?: number | null): string {
  if (!cost || cost <= 1) return "border-slate-500/75 text-slate-200";
  if (cost === 2) return "border-emerald-400/80 text-emerald-200";
  if (cost === 3) return "border-sky-400/85 text-sky-200";
  if (cost === 4) return "border-fuchsia-400/85 text-fuchsia-200";
  return "border-amber-300/90 text-amber-200";
}

export function costTileClass(cost?: number | null): string {
  if (!cost || cost <= 1) return "border-slate-500/70 bg-slate-800/90 text-slate-100";
  if (cost === 2) return "border-emerald-400/80 bg-emerald-950/75 text-emerald-100";
  if (cost === 3) return "border-sky-400/80 bg-sky-950/75 text-sky-100";
  if (cost === 4) return "border-fuchsia-400/85 bg-fuchsia-950/75 text-fuchsia-100";
  return "border-amber-300/90 bg-amber-950/75 text-amber-100";
}

export const TIER_BADGE: Record<string, string> = {
  S: "border-amber-300/75 bg-amber-500/25 text-amber-200",
  A: "border-cyan-300/70 bg-cyan-500/20 text-cyan-100",
  B: "border-emerald-400/65 bg-emerald-500/20 text-emerald-200",
  C: "border-slate-500/60 bg-slate-700/45 text-slate-200",
};

const SIZE_MAP = {
  xs: "h-4 w-4 text-[8px]",
  sm: "h-5 w-5 text-[9px]",
  md: "h-7 w-7 text-[10px]",
  lg: "h-9 w-9 text-[11px]",
} as const;

function monogram(name: string): string {
  const trimmed = name.trim();
  if (!trimmed) return "?";
  const parts = trimmed.split(/\s+/);
  if (parts.length >= 2) {
    return `${parts[0][0] ?? ""}${parts[1][0] ?? ""}`.toUpperCase();
  }
  return trimmed.slice(0, 2).toUpperCase();
}

/**
 * Hook-free Hextech icon tile: renders the real DataDragon asset on top of a
 * cost-colored monogram frame so offline/CDN errors degrade cleanly without
 * changing React hook counts.
 */
export default function AssetIcon({
  src,
  name,
  cost,
  size = "md",
  rounded = "md",
  className = "",
}: {
  src?: string | null;
  name: string;
  cost?: number | null;
  size?: keyof typeof SIZE_MAP;
  rounded?: "sm" | "md" | "full";
  className?: string;
}) {
  const radius =
    rounded === "full" ? "rounded-full" : rounded === "sm" ? "rounded" : "rounded-md";
  return (
    <span
      title={name}
      className={`relative inline-flex shrink-0 items-center justify-center overflow-hidden border font-bold select-none ${radius} ${
        SIZE_MAP[size]
      } ${costTileClass(cost)} ${className}`}
    >
      <span aria-hidden="true" className="leading-none opacity-90">
        {monogram(name)}
      </span>
      {src && (
        <img
          src={src}
          alt={name}
          loading="lazy"
          onError={(ev) => {
            ev.currentTarget.style.display = "none";
          }}
          className="absolute inset-0 h-full w-full object-cover"
        />
      )}
    </span>
  );
}
