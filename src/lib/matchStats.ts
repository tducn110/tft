import type {
  CatalogSummary, ChampionInfo, ItemInfo, MatchParticipantRecord, MatchRecord, TraitInfo,
} from "../types";

export interface TacticsSummary {
  games: number;
  avgPlacement: number | null;
  top4Count: number;
  top4Rate: number | null;
  winCount: number;
  winRate: number | null;
  avgLevel: number | null;
  avgDamage: number | null;
  avgLengthSecs: number | null;
  placementHistogram: [number, number, number, number, number, number, number, number];
}

export interface TacticsUnitStat {
  characterId: string; name: string; cost: number | null; iconUrl?: string;
  games: number; avgPlacement: number; top4Rate: number; winRate: number; threeStarRate: number;
}

export interface TacticsTraitStat {
  id: string; name: string; iconUrl?: string; games: number; avgPlacement: number; top4Rate: number;
}

export interface TacticsItemStat {
  id: string; name: string; iconUrl?: string; games: number; avgPlacement: number; top4Rate: number;
}

export interface TacticsStats {
  summary: TacticsSummary;
  unitStats: TacticsUnitStat[];
  traitStats: TacticsTraitStat[];
  itemStats: TacticsItemStat[];
  matchedGames: number;
}

/** Normalizes Riot tft-match-v1 tokens (`DA_19_Ahri`, `TFT19_Ahri`, `DA_Bodyguard19`, `DA_SpearOfShojin`) for catalog matching. */
export function normalizeMatchToken(raw: string): string {
  const lower = raw.trim().toLowerCase();
  if (!lower) return "";
  return lower
    .replace(/^tft\d*_item_/, "")
    .replace(/^tft_item_/, "")
    .replace(/^tft\d*_/, "")
    .replace(/^da_component_/, "")
    .replace(/^da_\d+_/, "")
    .replace(/^da_/, "")
    .replace(/_uniquetrait$/, "")
    .replace(/_emblemitem$/, "emblem")
    .replace(/emblemitem$/, "emblem")
    .replace(/(\D)\d{2}(?=_|$)/g, "$1")
    .replace(/[^a-z0-9]/g, "");
}

function humanizeToken(raw: string): string {
  return raw
    .replace(/^(TFT\d*_Item_|TFT_Item_|TFT\d*_|DA_Component_|DA_\d+_|DA_)/i, "")
    .replace(/_UniqueTrait$/i, "")
    .replace(/\d{2}$/, "")
    .replace(/_/g, " ")
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .trim() || raw;
}

function indexByToken<T extends { id: string; name: string }>(entries: T[]) {
  const byId = new Map<string, T>();
  const byNorm = new Map<string, T>();
  for (const e of entries) {
    byId.set(e.id.toLowerCase(), e);
    for (const key of [normalizeMatchToken(e.id), normalizeMatchToken(e.name)]) {
      if (key && !byNorm.has(key)) byNorm.set(key, e);
    }
  }
  return (raw: string): T | null => byId.get(raw.toLowerCase()) ?? byNorm.get(normalizeMatchToken(raw)) ?? null;
}

export function resolveCatalogChampion(characterId: string, catalog?: CatalogSummary | null): ChampionInfo | null {
  return indexByToken(catalog?.champions ?? [])(characterId);
}

export function resolveCatalogTrait(traitName: string, catalog?: CatalogSummary | null): TraitInfo | null {
  return indexByToken(catalog?.traits ?? [])(traitName);
}

export function resolveCatalogItem(itemName: string, catalog?: CatalogSummary | null): ItemInfo | null {
  return indexByToken([...(catalog?.items ?? []), ...(catalog?.componentItems ?? [])])(itemName);
}

export function findTargetParticipant(match: MatchRecord, targetPuuidOrRiotId: string): MatchParticipantRecord | null {
  const needle = targetPuuidOrRiotId.trim().toLowerCase();
  if (!needle) return null;
  const exact = match.participants.find((p) => p.puuid.toLowerCase() === needle || p.riotId.trim().toLowerCase() === needle);
  if (exact) return exact;
  const gameName = needle.split("#")[0];
  if (!gameName) return null;
  const byName = match.participants.filter((p) => p.riotId.trim().toLowerCase().split("#")[0] === gameName);
  return byName.length === 1 ? byName[0] : null;
}

const r1 = (n: number) => Math.round(n * 10) / 10;
const r2 = (n: number) => Math.round(n * 100) / 100;

interface StatAcc {
  id: string; name: string; cost: number | null; iconUrl?: string;
  games: number; placeSum: number; top4: number; wins: number; threeStars: number;
}

function recordAcc(
  map: Map<string, StatAcc>, key: string, id: string, name: string,
  cost: number | null, iconUrl: string | undefined, place: number, isTop4: boolean, isWin: boolean, isThreeStar: boolean,
) {
  let acc = map.get(key);
  if (!acc) {
    acc = { id, name, cost, iconUrl, games: 0, placeSum: 0, top4: 0, wins: 0, threeStars: 0 };
    map.set(key, acc);
  }
  acc.games += 1;
  acc.placeSum += place;
  if (isTop4) acc.top4 += 1;
  if (isWin) acc.wins += 1;
  if (isThreeStar) acc.threeStars += 1;
}

/** Computes strictly real tactics.tools-style aggregates from `tft-match-v1` matches. Zero fabricated stats. */
export function computeTacticsStats(
  matches: MatchRecord[],
  targetPuuidOrRiotId: string,
  catalog?: CatalogSummary | null,
): TacticsStats {
  const findChamp = indexByToken(catalog?.champions ?? []);
  const findTrait = indexByToken(catalog?.traits ?? []);
  const findItem = indexByToken([...(catalog?.items ?? []), ...(catalog?.componentItems ?? [])]);
  const histogram: [number, number, number, number, number, number, number, number] = [0, 0, 0, 0, 0, 0, 0, 0];

  let games = 0, placeSum = 0, top4Count = 0, winCount = 0, levelSum = 0, dmgSum = 0, lenSum = 0;
  const unitMap = new Map<string, StatAcc>();
  const traitMap = new Map<string, StatAcc>();
  const itemMap = new Map<string, StatAcc>();

  for (const match of matches) {
    const p = findTargetParticipant(match, targetPuuidOrRiotId);
    if (!p || !Number.isFinite(p.placement) || p.placement < 1 || p.placement > 8) continue;
    games += 1;
    const place = Math.round(p.placement);
    const isTop4 = place <= 4;
    const isWin = place === 1;
    placeSum += place;
    if (isTop4) top4Count += 1;
    if (isWin) winCount += 1;
    levelSum += p.level;
    dmgSum += p.totalDamageToPlayers;
    lenSum += match.gameLengthSecs;
    histogram[place - 1] += 1;

    const matchUnits = new Map<string, { rawId: string; champ: ChampionInfo | null; threeStar: boolean }>();
    const matchItems = new Set<string>();
    for (const u of p.units) {
      const champ = findChamp(u.characterId);
      const key = (champ?.id ?? u.characterId).toLowerCase();
      const prev = matchUnits.get(key);
      matchUnits.set(key, { rawId: champ?.id ?? u.characterId, champ, threeStar: Boolean(prev?.threeStar || u.tier >= 3) });
      for (const rawItem of u.itemNames) if (rawItem.trim()) matchItems.add(rawItem);
    }

    for (const [key, entry] of matchUnits) {
      recordAcc(unitMap, key, entry.champ?.id ?? entry.rawId, entry.champ?.name ?? humanizeToken(entry.rawId), entry.champ?.cost ?? null, entry.champ?.iconUrl || undefined, place, isTop4, isWin, entry.threeStar);
    }

    const seenItems = new Set<string>();
    for (const rawItem of matchItems) {
      const item = findItem(rawItem);
      const key = (item?.id ?? rawItem).toLowerCase();
      if (seenItems.has(key)) continue;
      seenItems.add(key);
      recordAcc(itemMap, key, item?.id ?? rawItem, item?.name ?? humanizeToken(rawItem), null, item?.iconUrl || undefined, place, isTop4, isWin, false);
    }

    const seenTraits = new Set<string>();
    for (const tr of p.traits) {
      if (tr.style <= 0) continue;
      const info = findTrait(tr.name);
      const key = (info?.id ?? tr.name).toLowerCase();
      if (seenTraits.has(key)) continue;
      seenTraits.add(key);
      recordAcc(traitMap, key, info?.id ?? tr.name, info?.name ?? humanizeToken(tr.name), null, info?.iconUrl || undefined, place, isTop4, isWin, false);
    }
  }

  const byUsage = (a: { games: number; avgPlacement: number; name: string }, b: { games: number; avgPlacement: number; name: string }) =>
    b.games - a.games || a.avgPlacement - b.avgPlacement || a.name.localeCompare(b.name);

  return {
    matchedGames: games,
    summary: {
      games,
      avgPlacement: games > 0 ? r2(placeSum / games) : null,
      top4Count,
      top4Rate: games > 0 ? r1((top4Count / games) * 100) : null,
      winCount,
      winRate: games > 0 ? r1((winCount / games) * 100) : null,
      avgLevel: games > 0 ? r2(levelSum / games) : null,
      avgDamage: games > 0 ? r1(dmgSum / games) : null,
      avgLengthSecs: games > 0 ? Math.round(lenSum / games) : null,
      placementHistogram: histogram,
    },
    unitStats: [...unitMap.values()].map((u) => ({
      characterId: u.id, name: u.name, cost: u.cost, iconUrl: u.iconUrl, games: u.games,
      avgPlacement: r2(u.placeSum / u.games), top4Rate: r1((u.top4 / u.games) * 100),
      winRate: r1((u.wins / u.games) * 100), threeStarRate: r1((u.threeStars / u.games) * 100),
    })).sort(byUsage),
    traitStats: [...traitMap.values()].map((t) => ({
      id: t.id, name: t.name, iconUrl: t.iconUrl, games: t.games,
      avgPlacement: r2(t.placeSum / t.games), top4Rate: r1((t.top4 / t.games) * 100),
    })).sort(byUsage),
    itemStats: [...itemMap.values()].map((it) => ({
      id: it.id, name: it.name, iconUrl: it.iconUrl, games: it.games,
      avgPlacement: r2(it.placeSum / it.games), top4Rate: r1((it.top4 / it.games) * 100),
    })).sort(byUsage),
  };
}
