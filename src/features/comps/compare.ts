import type { CatalogSummary, CompUnit, MetaComp } from "../../types";

export interface SharedUnitComparison {
  apiName: string;
  name: string;
  cost: number;
  starsA: number;
  starsB: number;
  itemsA: string[];
  itemsB: string[];
  sharedItems: string[];
  onlyAItems: string[];
  onlyBItems: string[];
  boardIndexA: number | null;
  boardIndexB: number | null;
}

export interface LabelComparison {
  shared: string[];
  onlyA: string[];
  onlyB: string[];
}

export interface TraitComparison {
  name: string;
  countA: number;
  countB: number;
  breakpoints: number[];
  activeA: number | null;
  activeB: number | null;
}

export interface CompositionComparison {
  core: {
    shared: SharedUnitComparison[];
    onlyA: CompUnit[];
    onlyB: CompUnit[];
    costA: number;
    costB: number;
  };
  early: LabelComparison;
  traits: TraitComparison[];
  augments: LabelComparison;
  unlocksA: { name: string; hint: string }[];
  unlocksB: { name: string; hint: string }[];
  positioningDifferences: SharedUnitComparison[];
}

function normalizeKey(value: string): string {
  return value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[đĐ]/g, "d")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");
}

function unitKey(unit: CompUnit): string {
  return normalizeKey(unit.apiName || unit.name);
}

function uniqueUnits(units: CompUnit[]): Map<string, CompUnit> {
  const result = new Map<string, CompUnit>();
  for (const unit of units) {
    const key = unitKey(unit);
    if (key && !result.has(key)) result.set(key, unit);
  }
  return result;
}

function compareLabels(valuesA: string[], valuesB: string[]): LabelComparison {
  const mapA = new Map<string, string>();
  const mapB = new Map<string, string>();
  for (const value of valuesA) {
    const key = normalizeKey(value);
    if (key && !mapA.has(key)) mapA.set(key, value);
  }
  for (const value of valuesB) {
    const key = normalizeKey(value);
    if (key && !mapB.has(key)) mapB.set(key, value);
  }
  return {
    shared: [...mapA].filter(([key]) => mapB.has(key)).map(([, value]) => value),
    onlyA: [...mapA].filter(([key]) => !mapB.has(key)).map(([, value]) => value),
    onlyB: [...mapB].filter(([key]) => !mapA.has(key)).map(([, value]) => value),
  };
}

function compareSharedUnit(unitA: CompUnit, unitB: CompUnit): SharedUnitComparison {
  const itemsA = new Map(unitA.items.map((item) => [normalizeKey(item.id || item.name), item.name]));
  const itemsB = new Map(unitB.items.map((item) => [normalizeKey(item.id || item.name), item.name]));
  return {
    apiName: unitA.apiName,
    name: unitA.name,
    cost: unitA.cost,
    starsA: unitA.stars,
    starsB: unitB.stars,
    itemsA: [...itemsA.values()],
    itemsB: [...itemsB.values()],
    sharedItems: [...itemsA].filter(([key]) => itemsB.has(key)).map(([, name]) => name),
    onlyAItems: [...itemsA].filter(([key]) => !itemsB.has(key)).map(([, name]) => name),
    onlyBItems: [...itemsB].filter(([key]) => !itemsA.has(key)).map(([, name]) => name),
    boardIndexA: unitA.boardIndex,
    boardIndexB: unitB.boardIndex,
  };
}

function countCoreTraits(comp: MetaComp, catalog: CatalogSummary): Map<string, { name: string; count: number }> {
  const championById = new Map(
    catalog.champions.map((champion) => [normalizeKey(champion.id), champion]),
  );
  const counts = new Map<string, { name: string; count: number }>();

  for (const unit of uniqueUnits(comp.coreUnits).values()) {
    const champion = championById.get(normalizeKey(unit.apiName));
    for (const name of champion?.traits ?? []) {
      const key = normalizeKey(name);
      const current = counts.get(key);
      counts.set(key, { name, count: (current?.count ?? 0) + 1 });
    }
  }
  return counts;
}

function activeBreakpoint(count: number, breakpoints: number[]): number | null {
  let active: number | null = null;
  for (const breakpoint of breakpoints) {
    if (count >= breakpoint) active = breakpoint;
  }
  return active;
}

function unlockRequirements(comp: MetaComp, catalog: CatalogSummary): { name: string; hint: string }[] {
  const championById = new Map(
    catalog.champions.map((champion) => [normalizeKey(champion.id), champion]),
  );
  const seen = new Set<string>();
  const result: { name: string; hint: string }[] = [];

  for (const unit of [...comp.coreUnits, ...comp.earlyUnits]) {
    const key = normalizeKey(unit.apiName);
    if (!key || seen.has(key)) continue;
    seen.add(key);
    const champion = championById.get(key);
    if (champion?.unlockHint) result.push({ name: unit.name, hint: champion.unlockHint });
  }
  return result;
}

/**
 * Structural comparison only. It does not estimate combat outcomes or matchup win rates.
 * Unit identity is matched by API ID; trait counts use unique core champions.
 */
export function compareCompositions(
  a: MetaComp,
  b: MetaComp,
  catalog: CatalogSummary,
): CompositionComparison {
  const unitsA = uniqueUnits(a.coreUnits);
  const unitsB = uniqueUnits(b.coreUnits);
  const shared: SharedUnitComparison[] = [];

  for (const [key, unitA] of unitsA) {
    const unitB = unitsB.get(key);
    if (unitB) shared.push(compareSharedUnit(unitA, unitB));
  }

  const traitCountsA = countCoreTraits(a, catalog);
  const traitCountsB = countCoreTraits(b, catalog);
  const traitInfo = new Map(
    catalog.traits.map((trait) => [normalizeKey(trait.name), trait]),
  );
  const traitKeys = new Set([...traitCountsA.keys(), ...traitCountsB.keys()]);
  const traits = [...traitKeys]
    .map((key) => {
      const traitA = traitCountsA.get(key);
      const traitB = traitCountsB.get(key);
      const info = traitInfo.get(key);
      const breakpoints = [...(info?.breakpoints ?? [])].sort((x, y) => x - y);
      const countA = traitA?.count ?? 0;
      const countB = traitB?.count ?? 0;
      return {
        name: info?.name ?? traitA?.name ?? traitB?.name ?? key,
        countA,
        countB,
        breakpoints,
        activeA: activeBreakpoint(countA, breakpoints),
        activeB: activeBreakpoint(countB, breakpoints),
      };
    })
    .sort((x, y) => x.name.localeCompare(y.name, "vi"));

  const earlyA = [...uniqueUnits(a.earlyUnits).values()].map((unit) => unit.name);
  const earlyB = [...uniqueUnits(b.earlyUnits).values()].map((unit) => unit.name);

  return {
    core: {
      shared,
      onlyA: [...unitsA].filter(([key]) => !unitsB.has(key)).map(([, unit]) => unit),
      onlyB: [...unitsB].filter(([key]) => !unitsA.has(key)).map(([, unit]) => unit),
      costA: [...unitsA.values()].reduce((sum, unit) => sum + unit.cost, 0),
      costB: [...unitsB.values()].reduce((sum, unit) => sum + unit.cost, 0),
    },
    early: compareLabels(earlyA, earlyB),
    traits,
    augments: compareLabels(a.augments, b.augments),
    unlocksA: unlockRequirements(a, catalog),
    unlocksB: unlockRequirements(b, catalog),
    positioningDifferences: shared.filter(
      (unit) => unit.boardIndexA !== null
        && unit.boardIndexB !== null
        && unit.boardIndexA !== unit.boardIndexB,
    ),
  };
}
