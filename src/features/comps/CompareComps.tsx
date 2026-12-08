import { useMemo, useState } from "react";
import type { CatalogSummary, CompUnit, MetaComp } from "../../types";
import { compareCompositions } from "./compare";

function unitLabel(unit: CompUnit): string {
  const items = unit.items.map((item) => item.name).filter(Boolean);
  return unit.name
    + " · " + unit.cost + "v"
    + " · " + unit.stars + "★"
    + (items.length ? " · " + items.join(" / ") : "");
}

function unitList(units: CompUnit[]) {
  if (!units.length) return <span className="text-slate-500">Không có</span>;
  return (
    <div className="space-y-1">
      {units.map((unit) => (
        <div key={unit.apiName} className="rounded bg-slate-950/70 px-1.5 py-1 text-[10px] text-slate-200">
          {unitLabel(unit)}
        </div>
      ))}
    </div>
  );
}

function textList(values: string[]) {
  return values.length
    ? <span>{values.join(" · ")}</span>
    : <span className="text-slate-500">Không có</span>;
}

function diffColumns(labelA: string, valuesA: string[], labelB: string, valuesB: string[]) {
  return (
    <div className="grid grid-cols-2 gap-1.5">
      <div className="min-w-0 rounded border border-cyan-500/20 bg-slate-950/60 p-1.5">
        <div className="mb-1 text-[9px] font-bold text-cyan-300">{labelA}</div>
        <div className="text-[10px] text-slate-200">{textList(valuesA)}</div>
      </div>
      <div className="min-w-0 rounded border border-amber-500/20 bg-slate-950/60 p-1.5">
        <div className="mb-1 text-[9px] font-bold text-amber-300">{labelB}</div>
        <div className="text-[10px] text-slate-200">{textList(valuesB)}</div>
      </div>
    </div>
  );
}

function summaryCard(comp: MetaComp, label: string, cost: number) {
  return (
    <div className="min-w-0 rounded border border-slate-700 bg-slate-950/75 p-1.5">
      <div className="text-[9px] font-bold text-slate-400">{label}</div>
      <div className="truncate text-[11px] font-bold text-slate-100">{comp.title}</div>
      <div className="mt-0.5 text-[9px] text-slate-300">
        {comp.tier} · {comp.style || "Linh hoạt"} · {comp.difficulty || "Chưa phân loại"}
      </div>
      <div className="text-[9px] text-slate-400">
        {comp.coreUnits.length} tướng · {cost} vàng tiền mua tướng
      </div>
    </div>
  );
}

export default function CompareComps({ catalog }: { catalog: CatalogSummary }) {
  const comps = catalog.comps ?? [];
  const [leftSlug, setLeftSlug] = useState(comps[0]?.slug ?? "");
  const [rightSlug, setRightSlug] = useState(
    comps.find((comp) => comp.slug !== comps[0]?.slug)?.slug ?? "",
  );

  const left = comps.find((comp) => comp.slug === leftSlug) ?? comps[0];
  const right = comps.find((comp) => comp.slug === rightSlug && comp.slug !== left?.slug)
    ?? comps.find((comp) => comp.slug !== left?.slug);
  const comparison = useMemo(
    () => left && right ? compareCompositions(left, right, catalog) : null,
    [left, right, catalog],
  );

  if (comps.length < 2) {
    return (
      <details className="rounded-lg border border-slate-700 bg-slate-900/80 p-2">
        <summary className="cursor-pointer text-[11px] font-semibold text-slate-100">So sánh đội hình</summary>
        <p className="mt-2 text-[10px] text-slate-400">Cần ít nhất hai đội hình trong catalog.</p>
      </details>
    );
  }

  return (
    <details className="rounded-lg border border-cyan-500/30 bg-slate-900/85 p-2">
      <summary className="cursor-pointer text-[11px] font-bold text-cyan-200">
        So sánh hai đội hình
      </summary>

      <div className="mt-2 space-y-2">
        <div className="grid grid-cols-2 gap-1.5">
          <label className="min-w-0 text-[9px] text-cyan-300">
            PHƯƠNG ÁN A
            <select
              aria-label="Đội hình A"
              value={left?.slug ?? ""}
              onChange={(event) => setLeftSlug(event.target.value)}
              className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-1.5 text-[10px] text-slate-100"
            >
              {comps.map((comp) => (
                <option key={comp.slug} value={comp.slug} disabled={comp.slug === right?.slug}>
                  {comp.title}
                </option>
              ))}
            </select>
          </label>
          <label className="min-w-0 text-[9px] text-amber-300">
            PHƯƠNG ÁN B
            <select
              aria-label="Đội hình B"
              value={right?.slug ?? ""}
              onChange={(event) => setRightSlug(event.target.value)}
              className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-1.5 text-[10px] text-slate-100"
            >
              {comps.map((comp) => (
                <option key={comp.slug} value={comp.slug} disabled={comp.slug === left?.slug}>
                  {comp.title}
                </option>
              ))}
            </select>
          </label>
        </div>

        {left && right && comparison && (
          <>
            <div className="grid grid-cols-2 gap-1.5">
              {summaryCard(left, "A", comparison.core.costA)}
              {summaryCard(right, "B", comparison.core.costB)}
            </div>

            <section className="space-y-1">
              <div className="text-[10px] font-bold text-slate-100">
                Core chung: {comparison.core.shared.length} · Riêng A: {comparison.core.onlyA.length} · Riêng B: {comparison.core.onlyB.length}
              </div>
              {comparison.core.shared.length ? (
                <div className="space-y-1">
                  {comparison.core.shared.map((unit) => (
                    <div key={unit.apiName} className="rounded border border-slate-700/80 bg-slate-950/65 p-1.5">
                      <div className="flex items-center justify-between gap-1 text-[10px] font-semibold text-slate-100">
                        <span>{unit.name}</span>
                        <span className="text-slate-400">A: {unit.starsA}★ · B: {unit.starsB}★</span>
                      </div>
                      <div className="grid grid-cols-2 gap-1 text-[9px]">
                        <span className="text-cyan-200">A: {unit.itemsA.join(" / ") || "Chưa gán đồ"}</span>
                        <span className="text-amber-200">B: {unit.itemsB.join(" / ") || "Chưa gán đồ"}</span>
                      </div>
                      {(unit.onlyAItems.length > 0 || unit.onlyBItems.length > 0) && (
                        <div className="text-[9px] text-slate-400">
                          Đồ khác nhau · A: {unit.onlyAItems.join(" / ") || "—"} · B: {unit.onlyBItems.join(" / ") || "—"}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              ) : (
                <p className="text-[10px] text-slate-500">Không có tướng core trùng nhau.</p>
              )}
              {diffColumns("Chỉ có ở A", comparison.core.onlyA.map(unitLabel), "Chỉ có ở B", comparison.core.onlyB.map(unitLabel))}
            </section>

            <section className="space-y-1">
              <div className="text-[10px] font-bold text-slate-100">Tộc/hệ theo core</div>
              {comparison.traits.length ? (
                <div className="space-y-0.5">
                  <div className="grid grid-cols-[1fr_1fr_1fr] gap-1 text-[9px] font-bold text-slate-500">
                    <span>Tộc/hệ</span><span>A</span><span>B</span>
                  </div>
                  {comparison.traits.map((trait) => (
                    <div key={trait.name} className="grid grid-cols-[1fr_1fr_1fr] gap-1 border-t border-slate-800 py-1 text-[9px]">
                      <span className="text-slate-200">{trait.name}</span>
                      <span className={trait.activeA !== null ? "text-cyan-200" : "text-slate-500"}>
                        {trait.countA ? trait.countA + (trait.activeA !== null ? " (mốc " + trait.activeA + ")" : "") : "—"}
                      </span>
                      <span className={trait.activeB !== null ? "text-amber-200" : "text-slate-500"}>
                        {trait.countB ? trait.countB + (trait.activeB !== null ? " (mốc " + trait.activeB + ")" : "") : "—"}
                      </span>
                    </div>
                  ))}
                </div>
              ) : (
                <p className="text-[10px] text-slate-500">Không có dữ liệu tộc/hệ cho core.</p>
              )}
            </section>

            <section className="space-y-1">
              <div className="text-[10px] font-bold text-slate-100">Đội hình giữ máu đầu trận</div>
              <div className="text-[9px] text-slate-400">Chung: {comparison.early.shared.join(" · ") || "Không có"}</div>
              {diffColumns("Riêng A", comparison.early.onlyA, "Riêng B", comparison.early.onlyB)}
            </section>

            <section className="space-y-1">
              <div className="text-[10px] font-bold text-slate-100">Lõi khuyến nghị</div>
              <div className="text-[9px] text-slate-400">Chung: {comparison.augments.shared.join(" · ") || "Không có"}</div>
              {diffColumns("Riêng A", comparison.augments.onlyA, "Riêng B", comparison.augments.onlyB)}
            </section>

            {(comparison.unlocksA.length > 0 || comparison.unlocksB.length > 0) && (
              <section className="space-y-1">
                <div className="text-[10px] font-bold text-slate-100">Điều kiện mở khóa</div>
                {diffColumns(
                  "A",
                  comparison.unlocksA.map((unit) => unit.name + ": " + unit.hint),
                  "B",
                  comparison.unlocksB.map((unit) => unit.name + ": " + unit.hint),
                )}
              </section>
            )}

            {comparison.positioningDifferences.length > 0 && (
              <section className="space-y-1">
                <div className="text-[10px] font-bold text-slate-100">Khác biệt vị trí trong board mẫu</div>
                {comparison.positioningDifferences.map((unit) => (
                  <div key={unit.apiName} className="text-[9px] text-slate-300">
                    {unit.name}: ô A {Number(unit.boardIndexA) + 1} · ô B {Number(unit.boardIndexB) + 1}
                  </div>
                ))}
              </section>
            )}
          </>
        )}

        <p className="border-t border-slate-800 pt-1.5 text-[9px] text-slate-500">
          So sánh cấu trúc đội hình, không dự đoán bài nào thắng hoặc khắc chế bài nào.
          Tổng vàng chỉ tính giá mua core, không tính XP, roll hay trang bị.
          Thống kê placement chưa được so sánh vì catalog hiện chưa lưu provenance đồng nhất.
        </p>
      </div>
    </details>
  );
}
