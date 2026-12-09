import { useMemo, useState } from "react";
import { Pin, RefreshCw, Repeat, RotateCcw, X } from "lucide-react";
import { TIER_BADGE } from "./components/ui/AssetIcon";
import { DataStatusBadge, EmptyState } from "./components/ui/ControlPrimitives";
import type { CatalogSummary, ChampionInfo, MetaComp } from "./types";

type Inputs = { champions: string[]; items: string[]; augments: string[] };
type Kind = keyof Inputs;

export interface PivotContextInput {
  boardChampions?: string[];
  seenChampions?: string[];
  manualChampions?: string[];
  traits?: string[];
  items?: string[];
  augments?: string[];
}

export interface PivotRankedResult {
  comp: MetaComp;
  score: number;
  boardMatches: string[];
  seenMatches: string[];
  manualMatches: string[];
  traitMatches: string[];
  itemMatches: string[];
  augmentMatches: string[];
}

const norm = (v: string) =>
  v.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d").trim();

export function rankPivots(comps: MetaComp[], input: Inputs) {
  const champions = new Set(input.champions);
  const items = new Set(input.items);
  const augSet = new Set(input.augments.map(norm));
  return comps
    .map((comp) => {
      const core = new Set(comp.coreUnits.map((unit) => unit.apiName.toLowerCase()));
      const early = new Set(comp.earlyUnits.map((unit) => unit.apiName.toLowerCase()));
      const bestItems = new Set(comp.coreUnits.flatMap((unit) => unit.items.map((item) => item.id)));
      const coreMatches = [...champions].filter((id) => core.has(id));
      const earlyMatches = [...champions].filter((id) => !core.has(id) && early.has(id));
      const itemMatches = [...items].filter((id) => bestItems.has(id));
      const seenAug = new Set<string>();
      const augmentMatches = comp.augments.filter((name) => {
        const k = norm(name);
        return augSet.has(k) && !seenAug.has(k) && Boolean(seenAug.add(k));
      });
      const score = 2 * (coreMatches.length + itemMatches.length + augmentMatches.length) + earlyMatches.length;
      return {
        comp,
        score,
        champions: [...coreMatches, ...earlyMatches],
        items: itemMatches,
        augments: augmentMatches,
      };
    })
    .filter((result) => result.score > 0)
    .sort((a, b) => b.score - a.score || a.comp.slug.localeCompare(b.comp.slug))
    .slice(0, 5);
}

export function rankPivotsWithContext(
  comps: MetaComp[],
  ctx: PivotContextInput,
  championByApi?: Map<string, ChampionInfo>,
): PivotRankedResult[] {
  const boardSet = new Set((ctx.boardChampions ?? []).map((id) => id.toLowerCase()));
  const seenSet = new Set((ctx.seenChampions ?? []).map((id) => id.toLowerCase()).filter((id) => !boardSet.has(id)));
  const manualSet = new Set((ctx.manualChampions ?? []).map((id) => id.toLowerCase()).filter((id) => !boardSet.has(id) && !seenSet.has(id)));
  const traitKeys = new Map<string, string>();
  for (const t of ctx.traits ?? []) {
    const k = norm(t);
    if (k && !traitKeys.has(k)) traitKeys.set(k, t);
  }
  const itemSet = new Set(ctx.items ?? []);
  const augKeys = new Map<string, string>();
  for (const a of ctx.augments ?? []) {
    const k = norm(a);
    if (k && !augKeys.has(k)) augKeys.set(k, a);
  }

  return comps
    .map((comp) => {
      const core = new Set(comp.coreUnits.map((u) => u.apiName.toLowerCase()));
      const early = new Set(comp.earlyUnits.map((u) => u.apiName.toLowerCase()));
      const bestItems = new Set(comp.coreUnits.flatMap((u) => u.items.map((it) => it.id)));
      const compTraits = new Set<string>();
      for (const u of comp.coreUnits) {
        for (const tr of championByApi?.get(u.apiName.toLowerCase())?.traits ?? []) compTraits.add(norm(tr));
      }
      const compAugs = new Set(comp.augments.map(norm));

      const boardCore = [...boardSet].filter((id) => core.has(id));
      const boardEarly = [...boardSet].filter((id) => !core.has(id) && early.has(id));
      const seenCore = [...seenSet].filter((id) => core.has(id));
      const seenEarly = [...seenSet].filter((id) => !core.has(id) && early.has(id));
      const manCore = [...manualSet].filter((id) => core.has(id));
      const manEarly = [...manualSet].filter((id) => !core.has(id) && early.has(id));
      const traitMatches = [...traitKeys.entries()].filter(([k]) => compTraits.has(k)).map(([, v]) => v);
      const itemMatches = [...itemSet].filter((id) => bestItems.has(id));
      const augmentMatches = [...augKeys.entries()].filter(([k]) => compAugs.has(k)).map(([, v]) => v);

      const score =
        3 * boardCore.length + 2 * boardEarly.length +
        2 * (seenCore.length + manCore.length + traitMatches.length + itemMatches.length + augmentMatches.length) +
        (seenEarly.length + manEarly.length);

      return {
        comp,
        score,
        boardMatches: [...boardCore, ...boardEarly],
        seenMatches: [...seenCore, ...seenEarly],
        manualMatches: [...manCore, ...manEarly],
        traitMatches,
        itemMatches,
        augmentMatches,
      };
    })
    .filter((r) => r.score > 0)
    .sort((a, b) => b.score - a.score || a.comp.slug.localeCompare(b.comp.slug))
    .slice(0, 5);
}

export interface PivotFinderProps {
  catalog: CatalogSummary;
  onPin: (slug: string) => void;
  defaultOpen?: boolean;
  liveBoardUnits?: { apiName: string; name: string }[];
  liveTraits?: { name: string; count: number | null }[];
  seenChampionsInMatch?: string[];
  liveAugments?: string[];
  liveShopUnits?: string[];
  liveItems?: string[];
  onResetMatchSeen?: () => void;
}

export default function PivotFinder({
  catalog, onPin, defaultOpen = false,
  liveBoardUnits = [], liveTraits = [], seenChampionsInMatch = [],
  liveAugments = [], liveShopUnits = [], liveItems = [], onResetMatchSeen,
}: PivotFinderProps) {
  const [input, setInput] = useState<Inputs>({ champions: [], items: [], augments: [] });
  const [autoSync, setAutoSync] = useState(true);
  const [syncNote, setSyncNote] = useState<string | null>(null);

  const { choices, names, championByApi, minBpByTrait } = useMemo(() => {
    const cByApi = new Map<string, ChampionInfo>();
    const minBp = new Map<string, number>();
    for (const tr of catalog.traits) {
      const active = tr.breakpoints.filter((n) => n > 0);
      if (active.length) minBp.set(norm(tr.name), Math.min(...active));
    }
    const championChoices = catalog.champions.map((ch) => {
      cByApi.set(ch.id.toLowerCase(), ch);
      return { id: ch.id.toLowerCase(), label: `${ch.name} · ${ch.cost}v · ${ch.traits.join(" / ")}`, shortLabel: ch.name };
    });
    const itemChoices = Array.from(
      new Map(
        [...catalog.items, ...catalog.comps.flatMap((c) => c.coreUnits.flatMap((u) => u.items))]
          .map((it) => [it.id, { id: it.id, label: it.name, shortLabel: it.name }]),
      ).values(),
    ).sort((a, b) => a.label.localeCompare(b.label, "vi"));
    const augmentChoices = [...new Set(catalog.comps.flatMap((c) => c.augments))]
      .sort((a, b) => a.localeCompare(b, "vi"))
      .map((name) => ({ id: name, label: name, shortLabel: name }));
    const grouped = { champions: championChoices, items: itemChoices, augments: augmentChoices };
    const labelMap = new Map(Object.values(grouped).flat().map(({ id, shortLabel }) => [id, shortLabel]));
    return { choices: grouped, names: labelMap, championByApi: cByApi, minBpByTrait: minBp };
  }, [catalog]);

  const boardIds = useMemo(() => [...new Set(liveBoardUnits.map((u) => u.apiName.toLowerCase()))], [liveBoardUnits]);
  const seenIds = useMemo(() => [...new Set([...seenChampionsInMatch, ...liveShopUnits].map((id) => id.toLowerCase()))], [seenChampionsInMatch, liveShopUnits]);
  const traitNames = useMemo(() => [...new Set(liveTraits.filter((t) => {
    if (!t.name) return false;
    const minBp = minBpByTrait.get(norm(t.name));
    return minBp !== undefined ? t.count !== null && t.count >= minBp : t.count === null || t.count > 0;
  }).map((t) => t.name))], [liveTraits, minBpByTrait]);
  const itemIds = useMemo(() => [...new Set(liveItems)], [liveItems]);
  const hasLiveSignals = boardIds.length > 0 || seenIds.length > 0 || traitNames.length > 0 || liveAugments.length > 0 || itemIds.length > 0;

  const results = useMemo(() => rankPivotsWithContext(catalog.comps, {
    boardChampions: autoSync ? boardIds : [],
    seenChampions: autoSync ? seenIds : [],
    manualChampions: input.champions,
    traits: autoSync ? traitNames : [],
    items: autoSync ? [...new Set([...itemIds, ...input.items])] : input.items,
    augments: autoSync ? [...liveAugments, ...input.augments] : input.augments,
  }, championByApi), [catalog.comps, autoSync, boardIds, seenIds, traitNames, itemIds, liveAugments, input, championByApi]);

  const groups: [Kind, string][] = [["champions", "Tướng đang có"], ["items", "Đồ đã ghép"], ["augments", "Lõi đã chọn"]];
  const manualCount = input.champions.length + input.items.length + input.augments.length;
  const effectiveCount = manualCount + (autoSync ? boardIds.length + seenIds.length + traitNames.length + itemIds.length + liveAugments.length : 0);

  function syncNowFromOcr() {
    if (!hasLiveSignals) { setSyncNote("Chưa có dữ liệu OCR từ trận đấu để đồng bộ."); return; }
    setAutoSync(true);
    setInput((cur) => ({
      ...cur,
      champions: [...new Set([...cur.champions, ...boardIds])],
      augments: [...new Set([...cur.augments, ...liveAugments])],
    }));
    setSyncNote(`Đã đồng bộ ${boardIds.length} tướng trên sân, ${seenIds.length} tướng đã mở và ${traitNames.length} tộc/hệ.`);
  }

  return (
    <details open={defaultOpen} className="ctrl-surface p-3">
      <summary className="flex cursor-pointer items-center justify-between gap-2 text-[13px] font-bold text-[#191719]">
        <span className="inline-flex items-center gap-1.5">
          <Repeat size={14} aria-hidden="true" className="text-[#B82035]" />
          <span>Tìm hướng xoay bài</span>
        </span>
        <DataStatusBadge status={hasLiveSignals && autoSync ? "recognized" : "manual"} compact />
      </summary>

      <div className="mt-3 space-y-2.5">
        <div className="rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] p-2.5 space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[11px] font-bold uppercase tracking-[0.03em] text-[#191719]">Live OCR &amp; Trận đấu</span>
              <DataStatusBadge status={hasLiveSignals ? "recognized" : "manual"} label={hasLiveSignals ? "Đang có tín hiệu trận" : "Chưa có OCR"} compact />
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                aria-pressed={autoSync}
                onClick={() => { setAutoSync((v) => !v); setSyncNote(null); }}
                className={`min-h-[28px] rounded-[4px] border px-2 py-0.5 text-[11px] font-semibold transition-colors ${autoSync ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#C5BFC4] bg-white text-[#29262A] hover:border-[#191719]"}`}
              >
                Tự đồng bộ từ OCR bàn cờ &amp; tướng đã mở
              </button>
              <button type="button" onClick={syncNowFromOcr} className="ctrl-btn min-h-[28px]">
                <RefreshCw size={12} aria-hidden="true" />
                <span>Đồng bộ từ OCR</span>
              </button>
              {onResetMatchSeen && seenIds.length > 0 && (
                <button type="button" onClick={() => { onResetMatchSeen(); setSyncNote("Đã làm mới danh sách tướng đã mở của trận."); }} className="ctrl-btn min-h-[28px]">
                  <RotateCcw size={12} aria-hidden="true" />
                  <span>Làm mới trận</span>
                </button>
              )}
            </div>
          </div>

          {hasLiveSignals ? (
            <div className="grid grid-cols-1 gap-1.5 text-[11px] sm:grid-cols-3">
              <div className="rounded-[4px] border border-[#DEDADD] bg-white px-2 py-1.5">
                <div className="font-semibold text-[#5A555C]">Trên sân / Soi (<span className="ctrl-num">{boardIds.length}</span>)</div>
                <div className="mt-0.5 truncate text-[#191719]">{boardIds.length ? boardIds.map((id) => names.get(id) ?? id).join(", ") : "--"}</div>
              </div>
              <div className="rounded-[4px] border border-[#DEDADD] bg-white px-2 py-1.5">
                <div className="font-semibold text-[#5A555C]">Tộc/Hệ OCR (<span className="ctrl-num">{traitNames.length}</span>)</div>
                <div className="mt-0.5 truncate text-[#191719]">{traitNames.length ? liveTraits.map((t) => (t.count != null ? `${t.count} ${t.name}` : t.name)).join(", ") : "--"}</div>
              </div>
              <div className="rounded-[4px] border border-[#DEDADD] bg-white px-2 py-1.5">
                <div className="font-semibold text-[#5A555C]">Đã mở trong trận / Shop (<span className="ctrl-num">{seenIds.length}</span>)</div>
                <div className="mt-0.5 truncate text-[#191719]">{seenIds.length ? seenIds.slice(0, 8).map((id) => names.get(id) ?? id).join(", ") + (seenIds.length > 8 ? ` +${seenIds.length - 8}` : "") : "--"}</div>
              </div>
            </div>
          ) : (
            <p className="text-[11px] text-[#5A555C]">Khi vào trận TFT, tướng trên sân, tộc/hệ OCR và tướng xuất hiện trong Shop sẽ tự động nạp vào bộ xếp hạng xoay bài.</p>
          )}
          {syncNote && <p role="status" className="text-[11px] font-medium text-[#2C563D]">{syncNote}</p>}
        </div>

        <div className="flex items-center justify-between gap-2 text-[12px] text-[#5A555C]">
          <span>Bổ sung thủ công tướng, đồ đã ghép hoặc lõi để tinh chỉnh xếp hạng.</span>
          {manualCount > 0 && (
            <button type="button" onClick={() => setInput({ champions: [], items: [], augments: [] })} className="ctrl-btn shrink-0">
              <RotateCcw size={12} aria-hidden="true" />
              <span>Xóa lọc tay</span>
            </button>
          )}
        </div>

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
          {groups.map(([kind, label]) => (
            <div key={kind} className="space-y-1.5">
              <label htmlFor={`pivot-${kind}`} className="block text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">
                {label}
                <select
                  id={`pivot-${kind}`}
                  name={`pivot_${kind}`}
                  autoComplete="off"
                  aria-label={label}
                  value=""
                  className="ctrl-input mt-1 w-full"
                  onChange={(event) => {
                    const id = event.target.value;
                    if (id) setInput((cur) => ({ ...cur, [kind]: [...new Set([...cur[kind], id])] }));
                  }}
                >
                  <option value="">Thêm {label.toLowerCase()}...</option>
                  {choices[kind].filter((o) => !input[kind].includes(o.id)).map((o) => <option key={o.id} value={o.id}>{o.label}</option>)}
                </select>
              </label>

              {input[kind].length > 0 && (
                <div className="flex flex-wrap gap-1">
                  {input[kind].map((id) => (
                    <button
                      key={id} type="button" aria-label={`Bỏ ${names.get(id) ?? id}`}
                      onClick={() => setInput((cur) => ({ ...cur, [kind]: cur[kind].filter((v) => v !== id) }))}
                      className="inline-flex min-h-[28px] items-center gap-1 rounded-[4px] border border-[#191719] bg-[#191719] px-2 py-0.5 text-[11px] font-semibold text-white hover:bg-[#29262A]"
                    >
                      <span>{names.get(id) ?? id}</span>
                      <X size={11} aria-hidden="true" />
                    </button>
                  ))}
                </div>
              )}
            </div>
          ))}
        </div>

        {effectiveCount === 0 ? (
          <EmptyState
            compact
            status="manual"
            title="Chưa chọn tướng, trang bị hoặc lõi"
            description="Thêm ít nhất một tướng, món đồ đã ghép hoặc vào trận để OCR tự nạp gợi ý 5 hướng xoay bài gần nhất."
          />
        ) : results.length > 0 ? (
          <ul className="divide-y divide-[#DEDADD] rounded-[4px] border border-[#DEDADD] bg-white">
            {results.map((r, idx) => (
              <li key={r.comp.slug} className="flex flex-wrap items-start justify-between gap-2 p-2.5">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className={`rounded-[2px] border px-1.5 py-0.5 text-[11px] font-bold leading-none ${TIER_BADGE[r.comp.tier] ?? "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]"}`}>
                      {r.comp.tier}
                    </span>
                    <span className="truncate text-[13px] font-semibold text-[#191719]">{r.comp.title}</span>
                    <span className="ctrl-num rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-semibold text-[#29262A]">
                      Điểm khớp: {r.score}
                    </span>
                  </div>
                  <div className="mt-1.5 flex flex-wrap gap-1 text-[11px]">
                    {r.boardMatches.length > 0 && (
                      <span className="rounded-[4px] border border-[#BFD8C8] bg-[#EDF5F0] px-1.5 py-0.5 font-medium text-[#2C563D]">
                        Trên sân: {r.boardMatches.map((id) => names.get(id) ?? id).join(", ")}
                      </span>
                    )}
                    {r.traitMatches.length > 0 && (
                      <span className="rounded-[4px] border border-[#191719] bg-[#191719] px-1.5 py-0.5 font-medium text-white">
                        Tộc/Hệ: {r.traitMatches.join(", ")}
                      </span>
                    )}
                    {r.seenMatches.length > 0 && (
                      <span className="rounded-[4px] border border-[#C1D3E3] bg-[#EDF3F8] px-1.5 py-0.5 text-[#32506D]">
                        Đã mở / Shop: {r.seenMatches.map((id) => names.get(id) ?? id).join(", ")}
                      </span>
                    )}
                    {r.manualMatches.length > 0 && (
                      <span className="rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[#29262A]">
                        Tướng chọn: {r.manualMatches.map((id) => names.get(id) ?? id).join(", ")}
                      </span>
                    )}
                    {r.itemMatches.length > 0 && (
                      <span className="rounded-[4px] border border-[#E6B3BC] bg-[#FBEAEC] px-1.5 py-0.5 text-[#821629]">
                        Đồ: {r.itemMatches.map((id) => names.get(id) ?? id).join(", ")}
                      </span>
                    )}
                    {r.augmentMatches.length > 0 && (
                      <span className="rounded-[4px] border border-[#C1D3E3] bg-[#EDF3F8] px-1.5 py-0.5 text-[#32506D]">
                        Lõi: {r.augmentMatches.join(", ")}
                      </span>
                    )}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => onPin(r.comp.slug)}
                  aria-label={`Ghim hướng xoay bài ${r.comp.title}`}
                  className={`ctrl-btn shrink-0 ${idx === 0 ? "ctrl-btn-primary" : ""}`}
                >
                  <Pin size={12} aria-hidden="true" />
                  <span>Ghim</span>
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <EmptyState compact status="missing" title="Chưa có đội hình khớp với lựa chọn." description="Thử bỏ bớt điều kiện hoặc chọn thêm tướng/trang bị khác." />
        )}
      </div>
    </details>
  );
}
