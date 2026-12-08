import { useMemo, useState } from "react";
import type { CatalogSummary, MetaComp } from "./types";

type Inputs = { champions: string[]; items: string[]; augments: string[] };
type Kind = keyof Inputs;

export function rankPivots(comps: MetaComp[], input: Inputs) {
  const champions = new Set(input.champions);
  const items = new Set(input.items);
  const augments = new Set(input.augments);
  return comps.map(comp => {
    const core = new Set(comp.coreUnits.map(unit => unit.apiName.toLowerCase()));
    const early = new Set(comp.earlyUnits.map(unit => unit.apiName.toLowerCase()));
    const bestItems = new Set(comp.coreUnits.flatMap(unit => unit.items.map(item => item.id)));
    const coreMatches = [...champions].filter(id => core.has(id));
    const earlyMatches = [...champions].filter(id => !core.has(id) && early.has(id));
    const itemMatches = [...items].filter(id => bestItems.has(id));
    const augmentMatches = [...augments].filter(name => comp.augments.includes(name));
    const score = 2 * (coreMatches.length + itemMatches.length + augmentMatches.length) + earlyMatches.length;
    return { comp, score, champions: [...coreMatches, ...earlyMatches], items: itemMatches, augments: augmentMatches };
  }).filter(result => result.score > 0)
    .sort((a, b) => b.score - a.score || a.comp.slug.localeCompare(b.comp.slug))
    .slice(0, 5);
}

export default function PivotFinder({ catalog, onPin }: { catalog: CatalogSummary; onPin: (slug: string) => void }) {
  const [input, setInput] = useState<Inputs>({ champions: [], items: [], augments: [] });
  const { choices, names } = useMemo(() => {
    const choices = {
      champions: catalog.champions.map(champion => ({ id: champion.id.toLowerCase(), label: `${champion.name} · ${champion.traits.join(" / ")}` })),
      items: Array.from(new Map([...catalog.items, ...catalog.comps.flatMap(comp => comp.coreUnits.flatMap(unit => unit.items))]
        .map(item => [item.id, { id: item.id, label: item.name }])).values()).sort((a, b) => a.label.localeCompare(b.label, "vi")),
      augments: [...new Set(catalog.comps.flatMap(comp => comp.augments))].sort((a, b) => a.localeCompare(b, "vi"))
        .map(name => ({ id: name, label: name })),
    };
    return { choices, names: new Map(Object.values(choices).flat().map(({ id, label }) => [id, label])) };
  }, [catalog]);
  const results = useMemo(() => rankPivots(catalog.comps, input), [catalog.comps, input]);
  const groups: [Kind, string][] = [["champions", "Tướng đang có"], ["items", "Đồ đã ghép"], ["augments", "Lõi đã chọn"]];

  return <details className="rounded-lg border border-slate-700 bg-slate-900/80 p-2">
    <summary className="cursor-pointer font-medium text-slate-100">Tìm hướng xoay bài</summary>
    <div className="mt-2 space-y-2">
      {groups.map(([kind, label]) => <div key={kind} className="space-y-1">
        <select aria-label={label} value="" className="w-full rounded border border-slate-700 bg-slate-950 p-1.5 text-slate-100"
          onChange={event => {
            const id = event.target.value;
            if (id) setInput(current => ({ ...current, [kind]: [...new Set([...current[kind], id])] }));
          }}>
          <option value="">Thêm {label.toLowerCase()}</option>
          {choices[kind].filter(option => !input[kind].includes(option.id)).map(option => <option key={option.id} value={option.id}>{option.label}</option>)}
        </select>
        {input[kind].length > 0 && <div className="flex flex-wrap gap-1">
          {input[kind].map(id => <button key={id} type="button" aria-label={`Bỏ ${names.get(id) ?? id}`} className="rounded bg-slate-800 px-1.5 py-1 text-[10px] text-slate-100"
            onClick={() => setInput(current => ({ ...current, [kind]: current[kind].filter(value => value !== id) }))}>
            {names.get(id) ?? id} ×
          </button>)}
        </div>}
      </div>)}
      {groups.some(([kind]) => input[kind].length > 0) && (results.length ? <ul className="divide-y divide-slate-700">
        {results.map(result => <li key={result.comp.slug} className="flex items-start justify-between gap-2 py-1.5">
          <div className="min-w-0">
            <div className="font-semibold text-slate-100">{result.comp.title}</div>
            <div className="text-[10px] text-slate-300">{[...result.champions, ...result.items, ...result.augments].map(id => names.get(id) ?? id).join(" · ")}</div>
          </div>
          <button type="button" className="shrink-0 rounded bg-emerald-900 px-2 py-1 text-emerald-100" onClick={() => onPin(result.comp.slug)}>Ghim</button>
        </li>)}
      </ul> : <p className="text-slate-300">Chưa có đội hình khớp với lựa chọn.</p>)}
    </div>
  </details>;
}
