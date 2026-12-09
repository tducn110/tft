import { useMemo, useState } from "react";
import { BookOpen, Heart, Pin, Search, X } from "lucide-react";
import AssetIcon, { TIER_BADGE } from "../../components/ui/AssetIcon";
import { EmptyState, MetricTile } from "../../components/ui/ControlPrimitives";
import PivotFinder from "../../PivotFinder";
import type {
  AugmentInfo, CatalogSummary, ChampionInfo, CompSuggestion, ItemInfo, MetaComp, TraitInfo,
} from "../../types";
import CompareComps from "./CompareComps";
import PinnedCompCard from "./PinnedCompCard";
import { extractPinnedUnlocks, matchesStyleFilter, summarizePinnedTraits } from "./catalogSelectors";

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

const normalizeSearch = (value: string) =>
  value.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d").trim();

const TIER_FILTERS: [TierFilter, string][] = [
  ["ALL", "Tất cả"], ["S", "Tier S"], ["A", "Tier A"], ["B", "Tier B"], ["FAV", "Yêu thích"],
];
const STYLE_FILTERS: [StyleFilter, string][] = [
  ["ALL", "Mọi lối chơi"], ["FAST8", "Fast 8"], ["FAST9", "Fast 9"], ["REROLL", "Reroll"],
];

export interface CompsTabProps {
  catalog: CatalogSummary | null;
  pinnedComp: MetaComp | null | undefined;
  pinnedTraits?: TraitSummary[];
  pinnedUnlocks?: { id: string; name: string; hint: string }[];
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
}

export default function CompsTab({
  catalog, pinnedComp, suggestedComps, filteredComps, championByApi, itemById, augmentByName,
  traitByName, favorites, showBoard, compQuery, tierFilter, styleFilter, copiedSlug, copiedCodeSlug,
  onToggleBoard, onQueryChange, onTierChange, onStyleChange, onToggleFavorite, onPin, onCopySummary, onCopyTeamCode,
}: CompsTabProps) {
  const [selectedSlug, setSelectedSlug] = useState<string | null>(null);
  const [compareTarget, setCompareTarget] = useState<{ slug: string; nonce: number } | null>(null);

  const displayedComps = useMemo(() => {
    const q = normalizeSearch(compQuery);
    if (!q || !catalog) return filteredComps;
    return catalog.comps
      .filter((c) => {
        if (tierFilter === "FAV" && !favorites.has(c.slug)) return false;
        if (tierFilter !== "ALL" && tierFilter !== "FAV" && c.tier !== tierFilter) return false;
        if (!matchesStyleFilter(c.style, styleFilter)) return false;
        return (
          normalizeSearch(c.title).includes(q) ||
          normalizeSearch(c.style).includes(q) ||
          c.coreUnits.some((u) => {
            if (normalizeSearch(u.name).includes(q)) return true;
            const info = championByApi.get(u.apiName.toLowerCase());
            return info ? info.traits.some((t) => normalizeSearch(t).includes(q)) : false;
          }) ||
          c.augments.some((a) => normalizeSearch(a).includes(q))
        );
      })
      .slice(0, 30);
  }, [catalog, compQuery, filteredComps, tierFilter, styleFilter, favorites, championByApi]);

  const selectedComp =
    (selectedSlug === pinnedComp?.slug || selectedSlug === null ? pinnedComp : null) ??
    displayedComps.find((comp) => comp.slug === selectedSlug) ??
    catalog?.comps.find((comp) => comp.slug === selectedSlug) ??
    displayedComps.find((comp) => comp.slug === pinnedComp?.slug) ??
    displayedComps[0] ??
    null;

  const selectedTraits = selectedComp ? summarizePinnedTraits(selectedComp, championByApi, traitByName) : [];
  const selectedUnlocks = selectedComp ? extractPinnedUnlocks(selectedComp, championByApi) : [];
  const coreGoldCost = selectedComp ? selectedComp.coreUnits.reduce((sum, u) => sum + u.cost, 0) : 0;

  return (
    <div
      aria-label="Tra cứu đội hình"
      className="grid min-h-0 grid-cols-1 gap-3 lg:grid-cols-[minmax(260px,0.9fr)_minmax(0,1.55fr)] xl:h-full xl:grid-cols-[minmax(260px,0.85fr)_minmax(0,1.6fr)_minmax(240px,0.78fr)]"
    >
      <section aria-label="Danh sách đội hình" className="ctrl-surface flex min-h-0 flex-col p-3 xl:overflow-y-auto">
        <div className="mb-2 flex items-center justify-between gap-2">
          <div>
            <h2 className="ctrl-card-title">Thư viện đội hình</h2>
            <p className="ctrl-num text-[11px] text-[#5A555C]">{displayedComps.length} bài phù hợp</p>
          </div>
          <span className="ctrl-num rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-2 py-0.5 text-[11px] font-semibold text-[#29262A]">
            Mùa {catalog?.setNumber ?? "--"}
          </span>
        </div>

        <label className="relative block">
          <Search size={14} aria-hidden="true" className="pointer-events-none absolute left-2.5 top-2.5 text-[#5A555C]" />
          <input
            id="comp-search"
            name="compQuery"
            aria-label="Tìm đội hình"
            type="text"
            value={compQuery}
            onChange={(e) => onQueryChange(e.target.value)}
            placeholder="Tìm bài, tướng, tộc hệ, lõi..."
            className="ctrl-input w-full pl-8 pr-8"
          />
          {compQuery && (
            <button
              type="button"
              aria-label="Xóa từ khóa tìm đội hình"
              onClick={() => onQueryChange("")}
              className="absolute right-1 top-1 inline-flex h-7 w-7 items-center justify-center rounded-[4px] text-[#5A555C] hover:bg-[#EFEEEC] hover:text-[#191719]"
            >
              <X size={13} aria-hidden="true" />
            </button>
          )}
        </label>

        <div className="mt-2 flex flex-wrap gap-1">
          {TIER_FILTERS.map(([id, label]) => (
            <button
              key={id}
              type="button"
              aria-pressed={tierFilter === id}
              onClick={() => onTierChange(id)}
              className={`min-h-[28px] rounded-[4px] border px-2 py-1 text-[11px] font-semibold transition-colors ${
                tierFilter === id ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#DEDADD] bg-[#EFEEEC] text-[#29262A] hover:border-[#191719]"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="mt-1.5 flex flex-wrap gap-1">
          {STYLE_FILTERS.map(([id, label]) => (
            <button
              key={id}
              type="button"
              aria-pressed={styleFilter === id}
              onClick={() => onStyleChange(id)}
              className={`min-h-[28px] rounded-[4px] border px-2 py-1 text-[11px] font-semibold transition-colors ${
                styleFilter === id ? "border-[#191719] bg-[#191719] text-white" : "border-[#DEDADD] bg-white text-[#29262A] hover:border-[#191719]"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="mt-2.5 space-y-1.5 xl:min-h-0 xl:flex-1 xl:overflow-y-auto xl:pr-1">
          {!catalog && <EmptyState compact status="missing" title="Đang tải danh mục đội hình..." />}
          {catalog && displayedComps.length === 0 && (
            <EmptyState compact status="missing" title="Không tìm thấy đội hình phù hợp." description="Thử đổi bộ lọc Hạng, Lối chơi hoặc xóa từ khóa tìm kiếm." />
          )}
          {displayedComps.map((comp) => {
            const selected = selectedComp?.slug === comp.slug;
            const isPinned = pinnedComp?.slug === comp.slug;
            const isFav = favorites.has(comp.slug);
            return (
              <article
                key={comp.slug}
                className={`rounded-[4px] border p-2 transition-colors ${
                  selected ? "border-[#B82035] border-l-[3px] border-l-[#B82035] bg-[#FBEAEC]/35" : "border-[#DEDADD] bg-white hover:border-[#29262A]"
                }`}
              >
                <div className="flex items-start gap-1.5">
                  <button type="button" aria-pressed={selected} onClick={() => setSelectedSlug(comp.slug)} className="min-w-0 flex-1 text-left">
                    <span className="flex items-center gap-1.5">
                      <span className={`shrink-0 rounded-[2px] border px-1.5 py-0.5 text-[11px] font-bold leading-none ${TIER_BADGE[comp.tier] ?? "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]"}`}>
                        {comp.tier}
                      </span>
                      <span className="truncate text-[13px] font-semibold text-[#191719]">{comp.title}</span>
                    </span>
                    <span className="mt-1 block truncate text-[11px] text-[#5A555C]">
                      {formatViStyle(comp.style)} · {comp.difficulty || "Chưa phân loại"}
                    </span>
                  </button>
                  <button
                    type="button"
                    aria-label={`${isFav ? "Bỏ yêu thích" : "Yêu thích"} ${comp.title}`}
                    aria-pressed={isFav}
                    onClick={() => onToggleFavorite(comp.slug)}
                    className={`inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[4px] border transition-colors ${
                      isFav ? "border-[#E6B3BC] bg-[#FBEAEC] text-[#B82035]" : "border-[#DEDADD] bg-white text-[#5A555C] hover:border-[#191719] hover:text-[#191719]"
                    }`}
                  >
                    <Heart size={13} aria-hidden="true" fill={isFav ? "currentColor" : "none"} />
                  </button>
                  <button
                    type="button"
                    aria-label={`${isPinned ? "Bỏ ghim" : "Ghim"} ${comp.title}`}
                    aria-pressed={isPinned}
                    onClick={() => { setSelectedSlug(comp.slug); onPin(isPinned ? null : comp.slug); }}
                    className={`inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[4px] border transition-colors ${
                      isPinned ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#DEDADD] bg-white text-[#5A555C] hover:border-[#B82035] hover:text-[#B82035]"
                    }`}
                  >
                    <Pin size={13} aria-hidden="true" />
                  </button>
                </div>

                <div className="mt-2 flex items-center gap-1 overflow-hidden">
                  {comp.coreUnits.slice(0, 8).map((unit, index) => (
                    <AssetIcon key={`${unit.apiName}-${index}`} src={championByApi.get(unit.apiName.toLowerCase())?.iconUrl} name={unit.name} cost={unit.cost} size="sm" />
                  ))}
                  {comp.coreUnits.length > 8 && (
                    <span className="ctrl-num shrink-0 text-[11px] font-semibold text-[#5A555C]">+{comp.coreUnits.length - 8}</span>
                  )}
                </div>

                {comp.stats && (
                  <div className="ctrl-num mt-1.5 text-[11px] font-medium text-[#2C563D]">
                    Top 4 {comp.stats.top4Rate.toFixed(1)}% · Hạng {comp.stats.avgPlace.toFixed(2)}
                  </div>
                )}
              </article>
            );
          })}
        </div>
      </section>

      <section aria-label="Chi tiết đội hình" className="min-w-0 space-y-3 xl:min-h-0 xl:overflow-y-auto xl:pr-1">
        {selectedComp ? (
          <PinnedCompCard
            pinnedComp={selectedComp}
            isPinned={pinnedComp?.slug === selectedComp.slug}
            pinnedTraits={selectedTraits}
            pinnedUnlocks={selectedUnlocks}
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
            onCompare={(slug) => setCompareTarget((prev) => ({ slug, nonce: (prev?.nonce ?? 0) + 1 }))}
          />
        ) : (
          <EmptyState status="missing" title="Chọn đội hình để xem chi tiết" description="Bấm vào một đội hình ở danh sách bên trái để xem bàn cờ 7x4, trang bị chuẩn và gợi ý vận hành." />
        )}

        {catalog && (
          <div className="grid grid-cols-1 gap-3 2xl:grid-cols-2">
            <PivotFinder key={`pivot-${catalog.setNumber}`} catalog={catalog} onPin={onPin} />
            <CompareComps
              key={`compare-${catalog.setNumber}-${compareTarget?.nonce ?? 0}`}
              catalog={catalog}
              initialLeftSlug={compareTarget?.slug ?? selectedComp?.slug}
              defaultOpen={Boolean(compareTarget)}
            />
          </div>
        )}
      </section>

      <aside aria-label="Thông tin đội hình" className="space-y-3 lg:col-span-2 xl:col-span-1 xl:min-h-0 xl:overflow-y-auto xl:pr-1">
        {selectedComp ? (
          <>
            <section className="ctrl-surface p-3">
              <h3 className="text-[12px] font-bold uppercase tracking-[0.03em] text-[#5A555C]">Thông tin bài</h3>
              <p className="mt-1 truncate text-[14px] font-bold text-[#191719]">{selectedComp.title}</p>
              <div className="mt-2.5 grid grid-cols-2 gap-2">
                <MetricTile label="Hạng" value={selectedComp.tier} emphasis={selectedComp.tier === "S" ? "accent" : "default"} />
                <MetricTile label="Tướng cốt lõi" value={`${selectedComp.coreUnits.length} tướng`} subtext={selectedComp.earlyUnits.length > 0 ? `+ ${selectedComp.earlyUnits.length} giữ máu` : undefined} />
                <MetricTile label="Giá mua cốt lõi" value={`${coreGoldCost}g`} />
                <MetricTile label="Trạng thái" value={pinnedComp?.slug === selectedComp.slug ? "Đang ghim" : "Đang xem"} emphasis={pinnedComp?.slug === selectedComp.slug ? "accent" : "default"} />
              </div>
              <dl className="mt-2.5 space-y-1 border-t border-[#DEDADD] pt-2 text-[12px]">
                <div className="flex justify-between gap-2">
                  <dt className="text-[#5A555C]">Lối chơi</dt>
                  <dd className="font-semibold text-[#191719]">{formatViStyle(selectedComp.style)}</dd>
                </div>
                <div className="flex justify-between gap-2">
                  <dt className="text-[#5A555C]">Độ khó</dt>
                  <dd className="font-semibold text-[#191719]">{selectedComp.difficulty || "Chưa phân loại"}</dd>
                </div>
              </dl>
            </section>

            <section className="ctrl-surface p-3">
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-[12px] font-bold uppercase tracking-[0.03em] text-[#5A555C]">Số liệu danh mục</h3>
                <span className="inline-flex items-center gap-1 rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-medium text-[#5A555C]">
                  <BookOpen size={11} aria-hidden="true" />
                  <span>Tĩnh</span>
                </span>
              </div>
              {selectedComp.stats ? (
                <div className="mt-2 grid grid-cols-2 gap-2">
                  <MetricTile label="Hạng TB" value={selectedComp.stats.avgPlace.toFixed(2)} />
                  <MetricTile label="Top 4" value={`${selectedComp.stats.top4Rate.toFixed(1)}%`} />
                  <MetricTile label="Tỉ lệ thắng" value={`${selectedComp.stats.winRate.toFixed(1)}%`} />
                  <MetricTile label="Mẫu" value={selectedComp.stats.sampleSize.toLocaleString("vi-VN")} />
                </div>
              ) : (
                <p className="mt-2 rounded-[4px] border border-dashed border-[#C5BFC4] bg-[#EFEEEC]/60 p-2.5 text-[12px] text-[#5A555C]">
                  Dataset hiện chưa có số liệu trận cho bài này.
                </p>
              )}
            </section>
          </>
        ) : (
          <EmptyState compact status="missing" title="Thông tin đội hình sẽ hiện ở đây." />
        )}

        <section className="ctrl-surface p-3">
          <div className="mb-2 flex items-center justify-between gap-2">
            <h3 className="text-[12px] font-bold uppercase tracking-[0.03em] text-[#5A555C]">Gợi ý theo trận</h3>
            <span className="ctrl-num rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-semibold text-[#191719]">
              {suggestedComps.length}
            </span>
          </div>
          <div className="space-y-1.5">
            {suggestedComps.slice(0, 4).map((s) => {
              const reasonText =
                [
                  s.matchedTraits.length > 0 && `Tộc/hệ đang kích hoạt: ${s.matchedTraits.join(", ")}`,
                  s.matchedOwnedUnits.length > 0 && `Đang có: ${s.matchedOwnedUnits.join(", ")}`,
                  s.matchedShopUnits.length > 0 && `Trong Shop: ${s.matchedShopUnits.join(", ")}`,
                ].filter(Boolean).join(" · ") || formatViStyle(s.style);
              return (
                <button
                  key={s.slug}
                  type="button"
                  onClick={() => setSelectedSlug(s.slug)}
                  className="block w-full rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] p-2 text-left transition-colors hover:border-[#B82035] hover:bg-white"
                >
                  <span className="flex items-center gap-1.5">
                    <span className={`shrink-0 rounded-[2px] border px-1.5 py-0.5 text-[11px] font-bold leading-none ${TIER_BADGE[s.tier] ?? "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]"}`}>
                      {s.tier}
                    </span>
                    <span className="truncate text-[12px] font-semibold text-[#191719]">{s.title}</span>
                  </span>
                  <span className="mt-1 block text-[11px] leading-snug text-[#29262A]">{reasonText}</span>
                </button>
              );
            })}
            {suggestedComps.length === 0 && (
              <p className="rounded-[4px] border border-dashed border-[#C5BFC4] bg-[#EFEEEC]/60 p-2 text-[12px] text-[#5A555C]">
                Vào trận hoặc chọn Demo để nhận gợi ý.
              </p>
            )}
          </div>
        </section>
      </aside>
    </div>
  );
}
