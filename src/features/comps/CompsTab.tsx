import { Heart, Pin, Search } from "lucide-react";
import AssetIcon, { TIER_BADGE } from "../../components/ui/AssetIcon";
import PivotFinder from "../../PivotFinder";
import CompareComps from "./CompareComps";
import type {
  AugmentInfo,
  CatalogSummary,
  ChampionInfo,
  CompSuggestion,
  ItemInfo,
  MetaComp,
  TraitInfo,
} from "../../types";
import PinnedCompCard from "./PinnedCompCard";

export type TierFilter = "ALL" | "S" | "A" | "B" | "FAV";
export type StyleFilter = "ALL" | "REROLL" | "FAST8" | "FAST9";

export function formatViStyle(style: string): string {
  const s = style.toLowerCase();
  if (s.includes("reroll")) return `Reroll (${style})`;
  if (s.includes("fast 9")) return "Fast 9 (Lên cấp 9)";
  if (s.includes("fast 8")) return "Up cấp 8 (Chủ lực 4v)";
  return style || "Linh hoạt";
}

export interface TraitSummary {
  name: string;
  iconUrl?: string;
  count: number;
  activeTierIdx: number;
}

export default function CompsTab({
  catalog,
  pinnedComp,
  pinnedTraits,
  pinnedUnlocks,
  suggestedComps,
  filteredComps,
  championByApi,
  itemById,
  augmentByName,
  traitByName,
  favorites,
  showBoard,
  compQuery,
  tierFilter,
  styleFilter,
  copiedSlug,
  copiedCodeSlug,
  onToggleBoard,
  onQueryChange,
  onTierChange,
  onStyleChange,
  onToggleFavorite,
  onPin,
  onCopySummary,
  onCopyTeamCode,
}: {
  catalog: CatalogSummary | null;
  pinnedComp: MetaComp | null | undefined;
  pinnedTraits: TraitSummary[];
  pinnedUnlocks: { id: string; name: string; hint: string }[];
  suggestedComps: CompSuggestion[];
  filteredComps: MetaComp[];
  championByApi: Map<string, ChampionInfo>;
  itemById: Map<string, ItemInfo>;
  augmentByName: Map<string, AugmentInfo>;
  traitByName: Map<string, TraitInfo>;
  favorites: Set<string>;
  showBoard: boolean;
  compQuery: string;
  tierFilter: TierFilter;
  styleFilter: StyleFilter;
  copiedSlug: string | null;
  copiedCodeSlug: string | null;
  onToggleBoard: () => void;
  onQueryChange: (q: string) => void;
  onTierChange: (t: TierFilter) => void;
  onStyleChange: (s: StyleFilter) => void;
  onToggleFavorite: (slug: string) => void;
  onPin: (slug: string | null) => void;
  onCopySummary: (comp: MetaComp) => void;
  onCopyTeamCode: (comp: MetaComp) => void;
}) {
  return (
    <div className="space-y-2.5">
      {catalog && <PivotFinder key={catalog.setNumber} catalog={catalog} onPin={onPin} />}
      {catalog && <CompareComps key={catalog.setNumber} catalog={catalog} />}

      {pinnedComp && (
        <PinnedCompCard
          pinnedComp={pinnedComp}
          pinnedTraits={pinnedTraits}
          pinnedUnlocks={pinnedUnlocks}
          championByApi={championByApi}
          itemById={itemById}
          augmentByName={augmentByName}
          traitByName={traitByName}
          showBoard={showBoard}
          copiedSlug={copiedSlug}
          copiedCodeSlug={copiedCodeSlug}
          onToggleBoard={onToggleBoard}
          onPin={onPin}
          onCopySummary={onCopySummary}
          onCopyTeamCode={onCopyTeamCode}
        />
      )}

      {!pinnedComp && suggestedComps.length > 0 && (
        <div className="hex-card-cyan rounded-lg p-2">
          <div className="mb-1.5 text-[10px] font-bold tracking-wide text-cyan-300">
            ĐỀ XUẤT ĐỘI HÌNH
          </div>
          <div className="space-y-1.5">
            {suggestedComps.map((sug) => (
              <div
                key={sug.slug}
                className="flex items-center justify-between gap-2 rounded border border-slate-700/80 bg-slate-950/80 px-2 py-1.5"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5">
                    <span
                      className={`rounded border px-1 text-[10px] font-bold ${
                        TIER_BADGE[sug.tier] ?? "border-slate-700 text-slate-300"
                      }`}
                    >
                      {sug.tier}
                    </span>
                    <span className="truncate text-[12px] font-bold text-slate-100">
                      {sug.title}
                    </span>
                  </div>
                  <div className="text-[10px] text-cyan-200/85">
                    {[
                      sug.matchedTraits.length > 0 && `Tộc/hệ đang kích hoạt: ${sug.matchedTraits.join(", ")}`,
                      sug.matchedOwnedUnits.length > 0 && `Đang có: ${sug.matchedOwnedUnits.join(", ")}`,
                      sug.matchedShopUnits.length > 0 && `Trong Shop: ${sug.matchedShopUnits.join(", ")}`,
                    ].filter(Boolean).join(" · ") || formatViStyle(sug.style)}
                  </div>
                </div>
                <button
                  onClick={() => onPin(sug.slug)}
                  className="shrink-0 rounded border border-cyan-400/50 bg-cyan-500/20 px-2 py-1 text-[10px] font-bold text-cyan-100 hover:bg-cyan-500/35"
                >
                  Ghim bài
                </button>
              </div>
            ))}
          </div>
        </div>
      )}

      <div className="space-y-1.5">
        <div className="relative">
          <Search size={13} className="absolute left-2.5 top-2 text-amber-300/75" />
          <input
            type="text"
            value={compQuery}
            onChange={(e) => onQueryChange(e.target.value)}
            placeholder="Tìm đội hình, tướng, tộc hệ, lõi (vd: Pháp Sư, Ahri)..."
            className="w-full rounded-md border border-slate-700/90 bg-slate-950/90 py-1.5 pl-7 pr-2.5 text-[11px] text-slate-100 placeholder-slate-500 focus:border-amber-400/80 focus:outline-none"
          />
        </div>
        <div className="flex flex-wrap items-center gap-1 text-[10px]">
          {(
            [
              ["ALL", "Tất cả"],
              ["S", "Tier S"],
              ["A", "Tier A"],
              ["B", "Tier B"],
              ["FAV", "Yêu thích"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              onClick={() => onTierChange(id)}
              className={`rounded border px-1.5 py-0.5 font-semibold ${
                tierFilter === id
                  ? "border-amber-400 bg-amber-500/25 text-amber-100"
                  : "border-slate-800 bg-slate-900/90 text-slate-400 hover:text-slate-200"
              }`}
            >
              {label}
            </button>
          ))}
          <span className="mx-0.5 text-slate-700">|</span>
          {(
            [
              ["ALL", "Mọi bài"],
              ["FAST8", "Fast 8"],
              ["FAST9", "Fast 9"],
              ["REROLL", "Reroll"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              onClick={() => onStyleChange(id)}
              className={`rounded border px-1.5 py-0.5 font-semibold ${
                styleFilter === id
                  ? "border-cyan-400 bg-cyan-500/20 text-cyan-100"
                  : "border-slate-800 bg-slate-900/90 text-slate-400 hover:text-slate-200"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      <div className="space-y-1.5">
        {filteredComps.map((comp) => {
          const isPinned = pinnedComp?.slug === comp.slug;
          const isFav = favorites.has(comp.slug);
          return (
            <div
              key={comp.slug}
              className={`rounded-lg p-2 transition-colors ${
                isPinned ? "hex-card-gold" : "hex-card hover:border-amber-400/40"
              }`}
            >
              <div className="flex items-center justify-between gap-1.5">
                <div className="flex min-w-0 items-center gap-1.5">
                  <span
                    className={`rounded border px-1.5 py-0.5 text-[10px] font-extrabold ${
                      TIER_BADGE[comp.tier] ?? "border-slate-700 bg-slate-800 text-slate-300"
                    }`}
                  >
                    {comp.tier}
                  </span>
                  <span className="truncate text-[12px] font-bold text-slate-100">
                    {comp.title}
                  </span>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <span className="text-[10px] text-cyan-300/85">{comp.style}</span>
                  <button
                    onClick={() => onToggleFavorite(comp.slug)}
                    title="Yêu thích"
                    className={`rounded p-1 ${
                      isFav ? "text-rose-400" : "text-slate-500 hover:text-slate-300"
                    }`}
                  >
                    <Heart size={11} fill={isFav ? "currentColor" : "none"} />
                  </button>
                  <button
                    onClick={() => onPin(isPinned ? null : comp.slug)}
                    className={`flex items-center gap-1 rounded border px-2 py-0.5 text-[10px] font-bold ${
                      isPinned
                        ? "border-amber-300/70 bg-amber-500/25 text-amber-100"
                        : "border-slate-700 bg-slate-900 text-slate-200 hover:border-amber-400/60 hover:text-amber-100"
                    }`}
                  >
                    <Pin size={10} />
                    {isPinned ? "Đang ghim" : "Ghim"}
                  </button>
                </div>
              </div>

              <div className="mt-1.5 flex flex-wrap items-center gap-1">
                {comp.coreUnits.map((u, idx) => {
                  const champ = championByApi.get(u.apiName.toLowerCase());
                  return (
                    <div key={`${u.apiName}-${idx}`} className="relative">
                      <AssetIcon
                        src={champ?.iconUrl}
                        name={`${u.name}${
                          u.items.length ? ` (${u.items.map((i) => i.name).join(", ")})` : ""
                        }`}
                        cost={u.cost}
                        size="md"
                      />
                      {u.items.length > 0 && (
                        <span className="absolute -bottom-0.5 -right-0.5 h-2 w-2 rounded-full border border-slate-950 bg-amber-300" />
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
