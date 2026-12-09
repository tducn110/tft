export function costBorderClass(cost?: number | null): string {
  if (!cost || cost <= 1) return "border-[#8C878E] text-[#29262A]";
  if (cost === 2) return "border-[#477B5C] text-[#2C563D]";
  if (cost === 3) return "border-[#52779B] text-[#32506D]";
  if (cost === 4) return "border-[#7E4D8B] text-[#5B3166]";
  return "border-[#B27B28] text-[#7D5415]";
}

export function costTileClass(cost?: number | null): string {
  if (!cost || cost <= 1) return "border-[#8C878E] bg-[#EFEEEC] text-[#191719]";
  if (cost === 2) return "border-[#477B5C] bg-[#EDF5F0] text-[#2C563D]";
  if (cost === 3) return "border-[#52779B] bg-[#EDF3F8] text-[#32506D]";
  if (cost === 4) return "border-[#7E4D8B] bg-[#F5EEF7] text-[#5B3166]";
  return "border-[#B27B28] bg-[#FAF3E6] text-[#7D5415]";
}

export function costBarClass(cost?: number | null): string {
  if (!cost || cost <= 1) return "bg-[#8C878E]";
  if (cost === 2) return "bg-[#477B5C]";
  if (cost === 3) return "bg-[#52779B]";
  if (cost === 4) return "bg-[#7E4D8B]";
  return "bg-[#B27B28]";
}

export const TIER_BADGE: Record<string, string> = {
  S: "border-[#B82035] bg-[#B82035] text-white",
  A: "border-[#191719] bg-[#191719] text-white",
  B: "border-[#477B5C] bg-[#EDF5F0] text-[#2C563D]",
  C: "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]",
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
 * Hook-free CONTROL asset icon tile: renders DataDragon artwork on top of a
 * cost-framed monogram fallback so offline/CDN failures degrade cleanly without
 * changing React hook counts.
 */
export default function AssetIcon({
  src,
  name,
  cost,
  size = "md",
  rounded = "sm",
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
    rounded === "full" ? "rounded-full" : rounded === "md" ? "rounded-[6px]" : "rounded-[4px]";
  return (
    <span
      title={name}
      className={`relative inline-flex shrink-0 items-center justify-center overflow-hidden border font-bold select-none ${radius} ${
        SIZE_MAP[size]
      } ${costTileClass(cost)} ${className}`}
    >
      <span aria-hidden="true" className="leading-none">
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
