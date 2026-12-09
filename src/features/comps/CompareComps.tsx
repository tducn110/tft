import { useMemo, useState } from "react";
import type { CatalogSummary, ChampionInfo, CompUnit, LobbyScoutBoard, MetaComp } from "../../types";
import { compareCompositions } from "./compare";

export interface LiveBoardSummary {
  label: string;
  units: { apiName: string; name: string; cost: number; stars?: number; items?: string[] }[];
  traits: { name: string; count: number | null }[];
  roundLabel?: string;
  level?: number | null;
}

export interface CompareCompsProps {
  catalog: CatalogSummary;
  initialLeftSlug?: string;
  initialRightSlug?: string;
  defaultOpen?: boolean;
  initialMode?: "meta" | "lobby";
  liveBoardSummary?: LiveBoardSummary | null;
  lobbyBoards?: LobbyScoutBoard[];
}

interface LobbyUnitInfo { key: string; name: string; cost: number; stars: number | null; items: string[]; }
interface LobbyEntry {
  id: string; label: string; sourceTag: string; roundLabel: string | null; level: number | null;
  contested: boolean; note?: string; units: LobbyUnitInfo[];
  traits: { key: string; name: string; count: number | null }[]; totalCost: number; carryUnit: LobbyUnitInfo | null;
}

const norm = (v: string) => v.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d").replace(/[^a-z0-9]/g, "");
const stripPrefix = (v: string) => v.replace(/^(tft\d*_|da_\d*_|da_|tft_)/i, "");
const unitLabel = (u: CompUnit) => `${u.name} · ${u.cost}v · ${u.stars}★${u.items.length ? ` · ${u.items.map((i) => i.name).filter(Boolean).join(" / ")}` : ""}`;
const lobbyUnitLabel = (u: LobbyUnitInfo) => `${u.name}${u.cost > 0 ? ` · ${u.cost}v` : ""}${u.stars ? ` · ${u.stars}★` : ""}${u.items.length ? ` · ${u.items.join(" / ")}` : ""}`;
const formatBoardCoord = (i: number) => `H${Math.floor(i / 7) + 1}-Ô${(i % 7) + 1} (#${i + 1})`;

function parseLobbyUnit(raw: string, champLookup: Map<string, ChampionInfo>): LobbyUnitInfo {
  const starMatch = raw.match(/([1-4])\s*[★*]|[:(]\s*([1-4])\s*s?[)]?/i);
  const stars = starMatch ? Number(starMatch[1] || starMatch[2]) : null;
  const cleaned = raw.replace(/\([^)]*\)/g, "").replace(/[1-4]\s*[★*]/g, "").replace(/:[1-4]$/g, "").trim();
  const champ = champLookup.get(norm(cleaned)) ?? champLookup.get(norm(stripPrefix(cleaned)));
  const name = champ?.name ?? (cleaned || raw);
  return { key: norm(champ?.id ?? name), name, cost: champ?.cost ?? 0, stars, items: [] };
}

function parseLobbyTrait(raw: string, traitLookup: Map<string, string>): { key: string; name: string; count: number | null } {
  const lead = raw.match(/^(\d+)\s+(.+)$/);
  const trail = raw.match(/^(.+?)\s*\(?(\d+)\)?$/);
  const count = lead ? Number(lead[1]) : trail ? Number(trail[2]) : null;
  const base = (lead ? lead[2] : trail ? trail[1] : raw).trim();
  const resolved = traitLookup.get(norm(base)) ?? traitLookup.get(norm(stripPrefix(base))) ?? base;
  return { key: norm(resolved), name: resolved, count };
}

function ValueChips({ values }: { values: string[] }) {
  if (values.length === 0) return <span className="text-[12px] text-[#5A555C]">Không có</span>;
  return (
    <div className="flex flex-wrap gap-1">
      {values.map((val, idx) => <span key={`${val}-${idx}`} className="rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] px-1.5 py-0.5 text-[11px] font-medium text-[#191719]">{val}</span>)}
    </div>
  );
}

function DiffColumns({ labelA, valuesA, labelB, valuesB }: { labelA: string; valuesA: string[]; labelB: string; valuesB: string[] }) {
  return (
    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
      <div className="min-w-0 rounded-[4px] border border-[#DEDADD] border-l-[3px] border-l-[#191719] bg-white p-2">
        <div className="mb-1 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#29262A]">{labelA}</div>
        <ValueChips values={valuesA} />
      </div>
      <div className="min-w-0 rounded-[4px] border border-[#E6B3BC] border-l-[3px] border-l-[#B82035] bg-white p-2">
        <div className="mb-1 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#821629]">{labelB}</div>
        <ValueChips values={valuesB} />
      </div>
    </div>
  );
}

function MetaSummaryCard({ comp, label, cost, accent }: { comp: MetaComp; label: string; cost: number; accent: "a" | "b" }) {
  const b = accent === "b";
  return (
    <div className={`min-w-0 rounded-[4px] border bg-white p-2.5 ${b ? "border-[#E6B3BC] border-l-[3px] border-l-[#B82035]" : "border-[#DEDADD] border-l-[3px] border-l-[#191719]"}`}>
      <div className="flex items-center justify-between gap-1.5">
        <span className={`rounded-[2px] px-1.5 py-0.5 text-[11px] font-bold leading-none text-white ${b ? "bg-[#B82035]" : "bg-[#191719]"}`}>Phương án {label}</span>
        <span className="ctrl-num rounded-[2px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-bold text-[#191719]">Tier {comp.tier}</span>
      </div>
      <div className="mt-1.5 truncate text-[13px] font-bold text-[#191719]">{comp.title}</div>
      <div className="mt-0.5 text-[11px] text-[#5A555C]">{comp.style || "Linh hoạt"} · {comp.difficulty || "Chưa phân loại"}</div>
      <div className="ctrl-num mt-1 text-[12px] font-semibold text-[#29262A]">{comp.coreUnits.length} tướng cốt lõi · {cost} vàng tiền mua tướng</div>
    </div>
  );
}

function LobbySummaryCard({ entry, label, accent }: { entry: LobbyEntry; label: string; accent: "a" | "b" }) {
  const b = accent === "b";
  return (
    <div className={`min-w-0 rounded-[4px] border bg-white p-2.5 ${b ? "border-[#E6B3BC] border-l-[3px] border-l-[#B82035]" : "border-[#DEDADD] border-l-[3px] border-l-[#191719]"}`}>
      <div className="flex flex-wrap items-center justify-between gap-1">
        <span className={`rounded-[2px] px-1.5 py-0.5 text-[11px] font-bold leading-none text-white ${b ? "bg-[#B82035]" : "bg-[#191719]"}`}>Bàn {label}</span>
        <div className="flex items-center gap-1">
          {entry.contested && <span className="rounded-[2px] bg-[#FBEAEC] px-1.5 py-0.5 text-[11px] font-bold text-[#821629]">Trùng bài</span>}
          <span className="ctrl-num rounded-[2px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-semibold text-[#29262A]">{entry.sourceTag}</span>
        </div>
      </div>
      <div className="mt-1.5 truncate text-[13px] font-bold text-[#191719]">{entry.label}</div>
      <div className="ctrl-num mt-0.5 text-[11px] text-[#5A555C]">
        Vòng: {entry.roundLabel ?? "--"} · Cấp: {entry.level ?? "--"} · {entry.units.length} tướng{entry.totalCost > 0 ? ` · ${entry.totalCost}v` : ""}
      </div>
      {entry.carryUnit && <div className="mt-1 truncate text-[11px] font-medium text-[#29262A]">Chủ lực giá cao: <strong>{entry.carryUnit.name}</strong> ({entry.carryUnit.cost}v{entry.carryUnit.stars ? ` · ${entry.carryUnit.stars}★` : ""})</div>}
      {entry.note && <div className="mt-0.5 truncate text-[11px] text-[#5A555C]">Ghi chú: {entry.note}</div>}
    </div>
  );
}

export default function CompareComps({
  catalog, initialLeftSlug, initialRightSlug, defaultOpen = false,
  initialMode = "meta", liveBoardSummary, lobbyBoards = [],
}: CompareCompsProps) {
  const comps = catalog.comps ?? [];
  const defaultLeft = (initialLeftSlug && comps.some((c) => c.slug === initialLeftSlug) ? initialLeftSlug : comps[0]?.slug) ?? "";
  const defaultRight = (initialRightSlug && initialRightSlug !== defaultLeft && comps.some((c) => c.slug === initialRightSlug)
    ? initialRightSlug : comps.find((c) => c.slug !== defaultLeft)?.slug) ?? "";

  const [mode, setMode] = useState<"meta" | "lobby">(initialMode);
  const [leftSlug, setLeftSlug] = useState(defaultLeft);
  const [rightSlug, setRightSlug] = useState(defaultRight);
  const [lobbyLeftId, setLobbyLeftId] = useState("");
  const [lobbyRightId, setLobbyRightId] = useState("");

  const { champLookup, traitLookup } = useMemo(() => {
    const cMap = new Map<string, ChampionInfo>();
    for (const c of catalog.champions ?? []) { cMap.set(norm(c.id), c); cMap.set(norm(stripPrefix(c.id)), c); cMap.set(norm(c.name), c); }
    const tMap = new Map<string, string>();
    for (const t of catalog.traits ?? []) { tMap.set(norm(t.id), t.name); tMap.set(norm(stripPrefix(t.id)), t.name); tMap.set(norm(t.name), t.name); }
    return { champLookup: cMap, traitLookup: tMap };
  }, [catalog.champions, catalog.traits]);

  const lobbyEntries = useMemo<LobbyEntry[]>(() => {
    const out: LobbyEntry[] = [];
    if (liveBoardSummary) {
      const units: LobbyUnitInfo[] = liveBoardSummary.units.map((u) => {
        const ch = champLookup.get(norm(u.apiName)) ?? champLookup.get(norm(u.name));
        return { key: norm(ch?.id ?? u.apiName ?? u.name), name: ch?.name ?? u.name, cost: u.cost || ch?.cost || 0, stars: u.stars ?? null, items: u.items ?? [] };
      });
      const traits = liveBoardSummary.traits.map((t) => ({ key: norm(t.name), name: t.name, count: t.count }));
      const totalCost = units.reduce((s, u) => s + u.cost, 0);
      const carryUnit = [...units].sort((a, b) => (b.items.length - a.items.length) || (b.cost - a.cost) || ((b.stars ?? 0) - (a.stars ?? 0)))[0] ?? null;
      out.push({ id: "__live_self__", label: liveBoardSummary.label || "Bàn cờ của bạn (OCR)", sourceTag: "OCR trực tiếp", roundLabel: liveBoardSummary.roundLabel ?? null, level: liveBoardSummary.level ?? null, contested: false, units, traits, totalCost, carryUnit });
    }
    for (const b of lobbyBoards.slice(0, 8)) {
      const units = b.units.map((raw) => parseLobbyUnit(raw, champLookup));
      const traits = b.traits.map((raw) => parseLobbyTrait(raw, traitLookup));
      const totalCost = units.reduce((s, u) => s + u.cost, 0);
      const carryUnit = [...units].sort((a, b2) => (b2.cost - a.cost) || ((b2.stars ?? 0) - (a.stars ?? 0)))[0] ?? null;
      out.push({ id: b.playerId, label: b.riotId || b.playerId, sourceTag: b.lastUpdatedRound ? `Vòng ${b.lastUpdatedRound}` : "Sảnh 8 nhà", roundLabel: b.lastUpdatedRound, level: null, contested: Boolean(b.contested), note: b.note, units, traits, totalCost, carryUnit });
    }
    return out;
  }, [liveBoardSummary, lobbyBoards, champLookup, traitLookup]);

  const left = comps.find((c) => c.slug === leftSlug) ?? comps[0];
  const right = comps.find((c) => c.slug === rightSlug && c.slug !== left?.slug) ?? comps.find((c) => c.slug !== left?.slug);
  const comparison = useMemo(() => (left && right ? compareCompositions(left, right, catalog) : null), [left, right, catalog]);

  const lobbyA = lobbyEntries.find((e) => e.id === lobbyLeftId) ?? lobbyEntries[0] ?? null;
  const lobbyB = lobbyEntries.find((e) => e.id === lobbyRightId && e.id !== lobbyA?.id) ?? lobbyEntries.find((e) => e.id !== lobbyA?.id) ?? null;
  const lobbyDiff = useMemo(() => {
    if (!lobbyA || !lobbyB) return null;
    const mapA = new Map(lobbyA.units.map((u) => [u.key, u]));
    const mapB = new Map(lobbyB.units.map((u) => [u.key, u]));
    const sharedUnits = [...mapA.entries()].filter(([k]) => mapB.has(k)).map(([k, a]) => ({ a, b: mapB.get(k)! }));
    const onlyA = [...mapA.entries()].filter(([k]) => !mapB.has(k)).map(([, u]) => u);
    const onlyB = [...mapB.entries()].filter(([k]) => !mapA.has(k)).map(([, u]) => u);
    const tA = new Map(lobbyA.traits.map((t) => [t.key, t]));
    const tB = new Map(lobbyB.traits.map((t) => [t.key, t]));
    const traitKeys = new Set([...tA.keys(), ...tB.keys()]);
    const traits = [...traitKeys].map((k) => ({ name: tA.get(k)?.name ?? tB.get(k)?.name ?? k, a: tA.get(k) ?? null, b: tB.get(k) ?? null }))
      .sort((x, y) => Number(Boolean(y.a && y.b)) - Number(Boolean(x.a && x.b)) || x.name.localeCompare(y.name, "vi"));
    return { sharedUnits, onlyA, onlyB, traits };
  }, [lobbyA, lobbyB]);

  if (comps.length < 2 && lobbyEntries.length < 2) {
    return (
      <details open={defaultOpen} className="ctrl-surface p-3">
        <summary className="cursor-pointer text-[13px] font-semibold text-[#191719]">So sánh đội hình</summary>
        <p className="mt-2 text-[12px] text-[#5A555C]">Cần ít nhất hai đội hình trong danh mục để so sánh cấu trúc.</p>
      </details>
    );
  }

  return (
    <details open={defaultOpen} className="ctrl-surface p-3">
      <summary className="flex cursor-pointer items-center justify-between gap-2 text-[13px] font-bold text-[#191719]">
        <span>So sánh hai đội hình</span>
        <span className="rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-medium text-[#5A555C]">Đối chiếu cấu trúc</span>
      </summary>

      <div className="mt-3 space-y-3">
        <div role="tablist" aria-label="Chế độ so sánh đội hình" className="flex flex-wrap gap-1.5">
          <button type="button" role="tab" aria-selected={mode === "meta"} onClick={() => setMode("meta")} className={`min-h-[30px] rounded-[4px] border px-2.5 py-1 text-[12px] font-semibold transition-colors ${mode === "meta" ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#DEDADD] bg-[#EFEEEC] text-[#29262A] hover:border-[#191719]"}`}>
            Danh mục Meta
          </button>
          <button type="button" role="tab" aria-selected={mode === "lobby"} onClick={() => setMode("lobby")} className={`inline-flex min-h-[30px] items-center gap-1.5 rounded-[4px] border px-2.5 py-1 text-[12px] font-semibold transition-colors ${mode === "lobby" ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#DEDADD] bg-[#EFEEEC] text-[#29262A] hover:border-[#191719]"}`}>
            <span>Sảnh 8 nhà / Trận đấu</span>
            <span className={`ctrl-num rounded-[2px] px-1 text-[11px] font-bold ${mode === "lobby" ? "bg-white/20 text-white" : "bg-white text-[#191719]"}`}>{lobbyEntries.length}</span>
          </button>
        </div>

        <div role="note" className="rounded-[4px] border border-[#C1D3E3] bg-[#EDF3F8] px-2.5 py-2 text-[12px] text-[#32506D]">
          So sánh cấu trúc đội hình, không dự đoán bài nào thắng hoặc khắc chế bài nào. Tổng vàng chỉ tính giá mua tướng cốt lõi, không tính XP, roll hay trang bị.
        </div>

        {mode === "meta" ? (
          <>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <label htmlFor="compare-comp-a" className="block min-w-0 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#29262A]">
                Phương án A
                <select id="compare-comp-a" name="compareCompA" autoComplete="off" aria-label="Đội hình A" value={left?.slug ?? ""} onChange={(e) => setLeftSlug(e.target.value)} className="ctrl-input mt-1 w-full">
                  {comps.map((c) => <option key={c.slug} value={c.slug} disabled={c.slug === right?.slug}>[{c.tier}] {c.title}</option>)}
                </select>
              </label>
              <label htmlFor="compare-comp-b" className="block min-w-0 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#821629]">
                Phương án B
                <select id="compare-comp-b" name="compareCompB" autoComplete="off" aria-label="Đội hình B" value={right?.slug ?? ""} onChange={(e) => setRightSlug(e.target.value)} className="ctrl-input mt-1 w-full">
                  {comps.map((c) => <option key={c.slug} value={c.slug} disabled={c.slug === left?.slug}>[{c.tier}] {c.title}</option>)}
                </select>
              </label>
            </div>

            {left && right && comparison && (
              <>
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <MetaSummaryCard comp={left} label="A" cost={comparison.core.costA} accent="a" />
                  <MetaSummaryCard comp={right} label="B" cost={comparison.core.costB} accent="b" />
                </div>

                <section className="space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] font-semibold text-[#191719]">
                    <span>Tướng cốt lõi</span>
                    <span className="ctrl-num text-[11px] text-[#5A555C]">Chung: {comparison.core.shared.length} · Riêng A: {comparison.core.onlyA.length} · Riêng B: {comparison.core.onlyB.length}</span>
                  </div>
                  {comparison.core.shared.length > 0 ? (
                    <div className="space-y-1.5">
                      {comparison.core.shared.map((u) => (
                        <div key={u.apiName} className="rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] p-2">
                          <div className="flex items-center justify-between gap-2 text-[12px] font-semibold text-[#191719]">
                            <span>{u.name} <span className="ctrl-num text-[11px] font-normal text-[#5A555C]">({u.cost}v)</span></span>
                            <span className="ctrl-num text-[11px] text-[#29262A]">A: {u.starsA}★ · B: {u.starsB}★</span>
                          </div>
                          <div className="mt-1 grid grid-cols-1 gap-1 text-[11px] sm:grid-cols-2">
                            <span className="text-[#29262A]"><strong>Đồ A:</strong> {u.itemsA.join(" / ") || "Chưa gán đồ"}</span>
                            <span className="text-[#821629]"><strong>Đồ B:</strong> {u.itemsB.join(" / ") || "Chưa gán đồ"}</span>
                          </div>
                          {(u.onlyAItems.length > 0 || u.onlyBItems.length > 0) && (
                            <div className="mt-1 text-[11px] text-[#5A555C]">Khác biệt trang bị · A: {u.onlyAItems.join(" / ") || "--"} · B: {u.onlyBItems.join(" / ") || "--"}</div>
                          )}
                        </div>
                      ))}
                    </div>
                  ) : (
                    <p className="rounded-[4px] border border-dashed border-[#C5BFC4] bg-[#EFEEEC]/60 px-2.5 py-2 text-[12px] text-[#5A555C]">Không có tướng cốt lõi trùng nhau giữa hai đội hình.</p>
                  )}
                  <DiffColumns labelA="Chỉ có ở A" valuesA={comparison.core.onlyA.map(unitLabel)} labelB="Chỉ có ở B" valuesB={comparison.core.onlyB.map(unitLabel)} />
                </section>

                <section className="space-y-1.5">
                  <h4 className="text-[12px] font-semibold text-[#191719]">Mốc tộc/hệ theo đội hình cốt lõi</h4>
                  {comparison.traits.length > 0 ? (
                    <div className="overflow-x-auto rounded-[4px] border border-[#DEDADD] bg-white">
                      <table className="w-full border-collapse text-left text-[12px]">
                        <thead><tr className="border-b border-[#DEDADD] bg-[#EFEEEC] text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]"><th scope="col" className="px-2.5 py-1.5">Tộc/Hệ</th><th scope="col" className="px-2.5 py-1.5 text-right">Phương án A</th><th scope="col" className="px-2.5 py-1.5 text-right">Phương án B</th></tr></thead>
                        <tbody className="divide-y divide-[#DEDADD]">
                          {comparison.traits.map((tr) => (
                            <tr key={tr.name}><td className="px-2.5 py-1.5 font-medium text-[#191719]">{tr.name}</td><td className={`ctrl-num px-2.5 py-1.5 text-right ${tr.activeA !== null ? "font-semibold text-[#191719]" : "text-[#5A555C]"}`}>{tr.countA ? `${tr.countA}${tr.activeA !== null ? ` (mốc ${tr.activeA})` : ""}` : "--"}</td><td className={`ctrl-num px-2.5 py-1.5 text-right ${tr.activeB !== null ? "font-semibold text-[#821629]" : "text-[#5A555C]"}`}>{tr.countB ? `${tr.countB}${tr.activeB !== null ? ` (mốc ${tr.activeB})` : ""}` : "--"}</td></tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  ) : <p className="text-[12px] text-[#5A555C]">Không có dữ liệu tộc/hệ cho đội hình cốt lõi.</p>}
                </section>

                <section className="space-y-1.5">
                  <h4 className="text-[12px] font-semibold text-[#191719]">Đội hình giữ máu đầu trận</h4>
                  <div className="text-[12px] text-[#5A555C]">Chung: {comparison.early.shared.join(" · ") || "Không có"}</div>
                  <DiffColumns labelA="Riêng A" valuesA={comparison.early.onlyA} labelB="Riêng B" valuesB={comparison.early.onlyB} />
                </section>

                <section className="space-y-1.5">
                  <h4 className="text-[12px] font-semibold text-[#191719]">Lõi công nghệ khuyến nghị</h4>
                  <div className="text-[12px] text-[#5A555C]">Chung: {comparison.augments.shared.join(" · ") || "Không có"}</div>
                  <DiffColumns labelA="Riêng A" valuesA={comparison.augments.onlyA} labelB="Riêng B" valuesB={comparison.augments.onlyB} />
                </section>

                {(comparison.unlocksA.length > 0 || comparison.unlocksB.length > 0) && (
                  <section className="space-y-1.5">
                    <h4 className="text-[12px] font-semibold text-[#191719]">Điều kiện mở khóa tướng</h4>
                    <DiffColumns labelA="Phương án A" valuesA={comparison.unlocksA.map((u) => `${u.name}: ${u.hint}`)} labelB="Phương án B" valuesB={comparison.unlocksB.map((u) => `${u.name}: ${u.hint}`)} />
                  </section>
                )}

                {comparison.positioningDifferences.length > 0 && (
                  <section className="space-y-1.5">
                    <h4 className="text-[12px] font-semibold text-[#191719]">Khác biệt vị trí trên bàn cờ mẫu</h4>
                    <div className="space-y-1 rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] p-2 text-[12px] text-[#29262A]">
                      {comparison.positioningDifferences.map((u) => (
                        <div key={u.apiName} className="flex flex-wrap items-center justify-between gap-2"><span className="font-semibold text-[#191719]">{u.name}</span><span className="ctrl-num text-[11px] text-[#5A555C]">A: {formatBoardCoord(Number(u.boardIndexA))} · B: {formatBoardCoord(Number(u.boardIndexB))}</span></div>
                      ))}
                    </div>
                  </section>
                )}
              </>
            )}
          </>
        ) : lobbyEntries.length < 2 ? (
          <div className="rounded-[4px] border border-dashed border-[#C5BFC4] bg-[#EFEEEC]/65 p-3 text-center">
            <div className="text-[13px] font-semibold text-[#191719]">Chưa đủ 2 bàn cờ trong sảnh để đối chiếu</div>
            <p className="mt-1 text-[12px] text-[#5A555C]">
              Đồng bộ lịch sử trận Riot API ở mục 04 — Lịch sử đấu hoặc ghi nhận đối thủ trong 02 — Thống kê &gt; Đối thủ để so sánh trực tiếp 8 nhà.
            </p>
          </div>
        ) : (
          <>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <label htmlFor="compare-lobby-a" className="block min-w-0 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#29262A]">
                Bàn cờ sảnh A
                <select id="compare-lobby-a" name="compareLobbyA" autoComplete="off" aria-label="Bàn cờ sảnh A" value={lobbyA?.id ?? ""} onChange={(e) => setLobbyLeftId(e.target.value)} className="ctrl-input mt-1 w-full">
                  {lobbyEntries.map((e) => <option key={e.id} value={e.id} disabled={e.id === lobbyB?.id}>{e.label} ({e.units.length} tướng)</option>)}
                </select>
              </label>
              <label htmlFor="compare-lobby-b" className="block min-w-0 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#821629]">
                Bàn cờ sảnh B
                <select id="compare-lobby-b" name="compareLobbyB" autoComplete="off" aria-label="Bàn cờ sảnh B" value={lobbyB?.id ?? ""} onChange={(e) => setLobbyRightId(e.target.value)} className="ctrl-input mt-1 w-full">
                  {lobbyEntries.map((e) => <option key={e.id} value={e.id} disabled={e.id === lobbyA?.id}>{e.label} ({e.units.length} tướng)</option>)}
                </select>
              </label>
            </div>

            {lobbyA && lobbyB && lobbyDiff && (
              <>
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <LobbySummaryCard entry={lobbyA} label="A" accent="a" />
                  <LobbySummaryCard entry={lobbyB} label="B" accent="b" />
                </div>

                <section className="space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] font-semibold text-[#191719]">
                    <span>Tướng trùng nhau / Khác biệt</span>
                    <span className="ctrl-num text-[11px] text-[#5A555C]">Trùng: {lobbyDiff.sharedUnits.length} · Riêng A: {lobbyDiff.onlyA.length} · Riêng B: {lobbyDiff.onlyB.length}</span>
                  </div>
                  {lobbyDiff.sharedUnits.length > 0 ? (
                    <div className="space-y-1.5">
                      {lobbyDiff.sharedUnits.map(({ a, b }) => (
                        <div key={a.key} className="rounded-[4px] border border-[#E6B3BC] bg-[#FBEAEC]/40 p-2">
                          <div className="flex items-center justify-between gap-2 text-[12px] font-semibold text-[#191719]">
                            <span>{a.name}{a.cost > 0 && <span className="ctrl-num text-[11px] font-normal text-[#5A555C]"> ({a.cost}v)</span>}</span>
                            <span className="ctrl-num text-[11px] text-[#821629]">A: {a.stars ? `${a.stars}★` : "--"} · B: {b.stars ? `${b.stars}★` : "--"}</span>
                          </div>
                          {(a.items.length > 0 || b.items.length > 0) && (
                            <div className="mt-1 grid grid-cols-1 gap-1 text-[11px] sm:grid-cols-2">
                              <span className="text-[#29262A]"><strong>Đồ A:</strong> {a.items.join(" / ") || "--"}</span>
                              <span className="text-[#821629]"><strong>Đồ B:</strong> {b.items.join(" / ") || "--"}</span>
                            </div>
                          )}
                        </div>
                      ))}
                    </div>
                  ) : (
                    <p className="rounded-[4px] border border-dashed border-[#C5BFC4] bg-[#EFEEEC]/60 px-2.5 py-2 text-[12px] text-[#5A555C]">Hai bàn cờ không có tướng trùng nhau.</p>
                  )}
                  <DiffColumns labelA={`Chỉ có ở ${lobbyA.label}`} valuesA={lobbyDiff.onlyA.map(lobbyUnitLabel)} labelB={`Chỉ có ở ${lobbyB.label}`} valuesB={lobbyDiff.onlyB.map(lobbyUnitLabel)} />
                </section>

                <section className="space-y-1.5">
                  <h4 className="text-[12px] font-semibold text-[#191719]">Tộc/Hệ giữa hai bàn cờ</h4>
                  {lobbyDiff.traits.length > 0 ? (
                    <div className="overflow-x-auto rounded-[4px] border border-[#DEDADD] bg-white">
                      <table className="w-full border-collapse text-left text-[12px]">
                        <thead><tr className="border-b border-[#DEDADD] bg-[#EFEEEC] text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]"><th scope="col" className="px-2.5 py-1.5">Tộc/Hệ</th><th scope="col" className="px-2.5 py-1.5 text-right">Bàn A</th><th scope="col" className="px-2.5 py-1.5 text-right">Bàn B</th></tr></thead>
                        <tbody className="divide-y divide-[#DEDADD]">
                          {lobbyDiff.traits.map((tr) => (
                            <tr key={tr.name} className={tr.a && tr.b ? "bg-[#FBEAEC]/30" : ""}><td className="px-2.5 py-1.5 font-medium text-[#191719]">{tr.name}</td><td className="ctrl-num px-2.5 py-1.5 text-right text-[#191719]">{tr.a ? (tr.a.count ?? "Có") : "--"}</td><td className="ctrl-num px-2.5 py-1.5 text-right text-[#821629]">{tr.b ? (tr.b.count ?? "Có") : "--"}</td></tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  ) : <p className="text-[12px] text-[#5A555C]">Chưa ghi nhận tộc/hệ trên hai bàn cờ này.</p>}
                </section>
              </>
            )}
          </>
        )}

        <p className="border-t border-[#DEDADD] pt-2 text-[11px] text-[#5A555C]">
          Thống kê thứ hạng chưa được so sánh trực tiếp vì bộ dữ liệu bản vá chưa lưu nguồn đối chiếu đồng nhất giữa các đội hình.
        </p>
      </div>
    </details>
  );
}
