import type {
  AugmentInfo,
  CatalogSummary,
  ChampionInfo,
  ItemInfo,
  MetaComp,
  TraitInfo,
} from "../../types";
import type { StyleFilter, TierFilter, TraitSummary } from "./CompsTab";

export function canCraftFromBag(recipe: string[], bagCounts: Map<string, number>): boolean {
  if (recipe.length !== 2) return false;
  if (recipe[0] === recipe[1]) return (bagCounts.get(recipe[0]) ?? 0) >= 2;
  return (bagCounts.get(recipe[0]) ?? 0) >= 1 && (bagCounts.get(recipe[1]) ?? 0) >= 1;
}

export function matchesStyleFilter(style: string, filter: StyleFilter): boolean {
  if (filter === "ALL") return true;
  const s = style.toLowerCase();
  if (filter === "REROLL") return s.includes("reroll");
  if (filter === "FAST8") return s.includes("fast 8");
  if (filter === "FAST9") return s.includes("fast 9");
  return true;
}

export function buildChampionByApi(catalog: CatalogSummary | null): Map<string, ChampionInfo> {
  const map = new Map<string, ChampionInfo>();
  for (const ch of catalog?.champions ?? []) map.set(ch.id.toLowerCase(), ch);
  return map;
}

export function buildTraitByName(catalog: CatalogSummary | null): Map<string, TraitInfo> {
  const map = new Map<string, TraitInfo>();
  for (const tr of catalog?.traits ?? []) map.set(tr.name, tr);
  return map;
}

export function buildAugmentByName(catalog: CatalogSummary | null): Map<string, AugmentInfo> {
  const map = new Map<string, AugmentInfo>();
  for (const aug of catalog?.augments ?? []) map.set(aug.name, aug);
  return map;
}

export function buildItemById(catalog: CatalogSummary | null): Map<string, ItemInfo> {
  const map = new Map<string, ItemInfo>();
  for (const it of [...(catalog?.items ?? []), ...(catalog?.componentItems ?? [])]) {
    map.set(it.id, it);
  }
  return map;
}

export function normalizeSearchText(value: string): string {
  return value.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/g, "d").trim();
}

export function filterMetaComps(
  catalog: CatalogSummary | null,
  compQuery: string,
  tierFilter: TierFilter,
  styleFilter: StyleFilter,
  favorites: Set<string>,
  championByApi: Map<string, ChampionInfo>,
): MetaComp[] {
  if (!catalog) return [];
  const q = normalizeSearchText(compQuery);
  return catalog.comps
    .filter((c) => {
      if (tierFilter === "FAV" && !favorites.has(c.slug)) return false;
      if (tierFilter !== "ALL" && tierFilter !== "FAV" && c.tier !== tierFilter) return false;
      if (!matchesStyleFilter(c.style, styleFilter)) return false;
      if (!q) return true;
      return (
        normalizeSearchText(c.title).includes(q) ||
        normalizeSearchText(c.style).includes(q) ||
        c.coreUnits.some((u) => {
          if (normalizeSearchText(u.name).includes(q)) return true;
          const info = championByApi.get(u.apiName.toLowerCase());
          return info ? info.traits.some((t) => normalizeSearchText(t).includes(q)) : false;
        }) ||
        c.augments.some((a) => normalizeSearchText(a).includes(q))
      );
    })
    .slice(0, 30);
}

export function summarizePinnedTraits(
  pinnedComp: MetaComp | null | undefined,
  championByApi: Map<string, ChampionInfo>,
  traitByName: Map<string, TraitInfo>,
): TraitSummary[] {
  if (!pinnedComp) return [];
  const counts = new Map<string, number>();
  const seen = new Set<string>();
  for (const u of pinnedComp.coreUnits) {
    const low = u.apiName.toLowerCase();
    if (seen.has(low)) continue;
    seen.add(low);
    for (const tr of championByApi.get(low)?.traits ?? []) {
      counts.set(tr, (counts.get(tr) ?? 0) + 1);
    }
  }
  return [...counts.entries()]
    .map(([name, count]) => {
      const trInfo = traitByName.get(name);
      const bps = trInfo?.breakpoints ?? [];
      const activeTierIdx = bps.reduce((acc, bp, idx) => (count >= bp ? idx : acc), -1);
      return { name, iconUrl: trInfo?.iconUrl, count, activeTierIdx };
    })
    .filter((t) => t.activeTierIdx >= 0 || t.count >= 2)
    .sort((a, b) => b.activeTierIdx - a.activeTierIdx || b.count - a.count)
    .slice(0, 7);
}

export function extractPinnedUnlocks(
  pinnedComp: MetaComp | null | undefined,
  championByApi: Map<string, ChampionInfo>,
): { id: string; name: string; hint: string }[] {
  if (!pinnedComp) return [];
  const out: { id: string; name: string; hint: string }[] = [];
  for (const u of pinnedComp.coreUnits) {
    const info = championByApi.get(u.apiName.toLowerCase());
    if (info?.unlockHint && !out.some((x) => x.id === info.id)) {
      out.push({ id: info.id, name: info.name, hint: info.unlockHint });
    }
  }
  return out;
}
