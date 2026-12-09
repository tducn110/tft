import { useMemo, useState } from "react";
import { BookOpen, Search, X } from "lucide-react";
import AssetIcon, { TIER_BADGE } from "../../components/ui/AssetIcon";
import { ControlTable, EmptyState, type ControlTableColumn } from "../../components/ui/ControlPrimitives";
import type { AugmentInfo, CatalogSummary, ChampionInfo, TraitInfo } from "../../types";

const groups = { champions: "Tướng", traits: "Tộc/Hệ", augments: "Lõi" } as const;
type Group = keyof typeof groups;

const normalize = (value: string) =>
  value.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d").trim();

export function referenceRows(catalog: CatalogSummary, group: Group, query: string) {
  const rows =
    group === "champions"
      ? catalog.champions.map((unit) => ({
          ...unit,
          meta: `${unit.cost} vàng · ${unit.traits.join(" / ")}`,
          detail: unit.unlockHint,
        }))
      : group === "traits"
        ? catalog.traits.map((trait) => ({
            ...trait,
            meta: `Mốc: ${trait.breakpoints.join(" / ") || "—"}`,
            detail: catalog.champions
              .filter((unit) => unit.traits.includes(trait.name))
              .map((unit) => unit.name)
              .join(", "),
          }))
        : (catalog.augments ?? []).map((augment) => ({
            ...augment,
            meta: [augment.rarity, augment.tier ? `Tier ${augment.tier}` : ""].filter(Boolean).join(" · "),
            detail: augment.description,
          }));
  const q = normalize(query);
  return rows.filter((row) => normalize(`${row.name} ${row.meta}`).includes(q));
}

export default function ReferenceTab({ catalog }: { catalog: CatalogSummary | null }) {
  const [group, setGroup] = useState<Group>("champions");
  const [query, setQuery] = useState("");
  const [costFilter, setCostFilter] = useState<number | "ALL">("ALL");
  const [tierFilter, setTierFilter] = useState<string>("ALL");

  const championsByTrait = useMemo(() => {
    const map = new Map<string, string[]>();
    for (const unit of catalog?.champions ?? []) {
      for (const tr of unit.traits) {
        const list = map.get(tr) ?? [];
        list.push(unit.name);
        map.set(tr, list);
      }
    }
    return map;
  }, [catalog]);

  if (!catalog) {
    return (
      <EmptyState
        status="missing"
        title="Chưa tải xong danh mục."
        description="Vui lòng chờ tiến trình nền nạp dữ liệu bản vá hiện tại."
      />
    );
  }

  const q = normalize(query);
  const filteredChampions = catalog.champions
    .filter((u) => (costFilter === "ALL" || u.cost === costFilter) && (!q || normalize(`${u.name} ${u.cost} vang ${u.traits.join(" ")} ${u.unlockHint}`).includes(q)))
    .sort((a, b) => a.cost - b.cost || a.name.localeCompare(b.name, "vi"));
  const filteredTraits = catalog.traits
    .filter((tr) => !q || normalize(`${tr.name} moc ${tr.breakpoints.join(" ")} ${(championsByTrait.get(tr.name) ?? []).join(" ")}`).includes(q))
    .sort((a, b) => a.name.localeCompare(b.name, "vi"));
  const filteredAugments = (catalog.augments ?? [])
    .filter((a) => (tierFilter === "ALL" || a.tier === tierFilter) && (!q || normalize(`${a.name} ${a.rarity} ${a.tier ?? ""} ${a.description}`).includes(q)))
    .sort((a, b) => a.name.localeCompare(b.name, "vi"));

  const championColumns: ControlTableColumn<ChampionInfo>[] = [
    {
      key: "name",
      header: "Tướng",
      render: (unit) => (
        <div className="flex items-center gap-2">
          <AssetIcon src={unit.iconUrl} name={unit.name} cost={unit.cost} size="sm" />
          <span className="font-semibold text-[#191719]">{unit.name}</span>
        </div>
      ),
    },
    {
      key: "cost",
      header: "Giá",
      align: "center",
      widthClass: "w-16",
      render: (unit) => <span className="ctrl-num font-bold text-[#29262A]">{unit.cost}v</span>,
    },
    {
      key: "traits",
      header: "Tộc/Hệ",
      render: (unit) => (
        <div className="flex flex-wrap gap-1">
          {unit.traits.map((tr) => (
            <span key={tr} className="rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-medium text-[#29262A]">
              {tr}
            </span>
          ))}
        </div>
      ),
    },
    {
      key: "unlock",
      header: "Mở khóa",
      render: (unit) =>
        unit.unlockHint ? <span className="text-[11px] text-[#7D5415]">{unit.unlockHint}</span> : <span className="text-[11px] text-[#5A555C]">--</span>,
    },
  ];

  const traitColumns: ControlTableColumn<TraitInfo>[] = [
    {
      key: "name",
      header: "Tộc/Hệ",
      render: (trait) => (
        <div className="flex items-center gap-2">
          <AssetIcon src={trait.iconUrl} name={trait.name} size="sm" />
          <span className="font-semibold text-[#191719]">{trait.name}</span>
        </div>
      ),
    },
    {
      key: "breakpoints",
      header: "Mốc kích hoạt",
      align: "center",
      widthClass: "w-32",
      render: (trait) => <span className="ctrl-num font-semibold text-[#191719]">{trait.breakpoints.join(" / ") || "--"}</span>,
    },
    {
      key: "units",
      header: "Tướng thuộc tộc/hệ",
      render: (trait) => <span className="text-[12px] text-[#29262A]">{(championsByTrait.get(trait.name) ?? []).join(", ") || "--"}</span>,
    },
  ];

  const visibleCount = group === "champions" ? filteredChampions.length : group === "traits" ? filteredTraits.length : filteredAugments.length;

  return (
    <section aria-label="Tra cứu TFT" className="space-y-3">
      <div className="ctrl-surface space-y-2.5 p-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="ctrl-card-title">Tra cứu danh mục bản vá</h2>
            <p className="ctrl-num text-[12px] text-[#5A555C]">Mùa {catalog.setNumber} · Bản vá {catalog.patch}</p>
          </div>
          <div className="flex items-center gap-2">
            <span className="ctrl-num rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-2 py-0.5 text-[11px] font-semibold text-[#191719]">
              {visibleCount} kết quả
            </span>
            <span className="inline-flex items-center gap-1 rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-2 py-0.5 text-[11px] font-medium text-[#5A555C]">
              <BookOpen size={11} aria-hidden="true" />
              <span>Dữ liệu tĩnh</span>
            </span>
          </div>
        </div>

        <div role="tablist" aria-label="Nhóm danh mục tra cứu" className="flex flex-wrap gap-1.5">
          {(Object.keys(groups) as Group[]).map((key) => (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={group === key}
              onClick={() => { setGroup(key); setQuery(""); setCostFilter("ALL"); setTierFilter("ALL"); }}
              className={`min-h-[30px] rounded-[4px] border px-3 py-1 text-[12px] font-semibold transition-colors ${
                group === key
                  ? "border-[#B82035] bg-[#B82035] text-white"
                  : "border-[#DEDADD] bg-[#EFEEEC] text-[#29262A] hover:border-[#191719]"
              }`}
            >
              {groups[key]}
            </button>
          ))}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <label className="relative min-w-[200px] flex-1">
            <Search size={14} aria-hidden="true" className="pointer-events-none absolute left-2.5 top-2.5 text-[#5A555C]" />
            <input
              id="reference-search"
              name="referenceQuery"
              aria-label="Tìm trong danh mục"
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Tìm tên tướng, tộc/hệ hoặc lõi (không cần dấu)..."
              className="ctrl-input w-full pl-8 pr-8"
            />
            {query && (
              <button
                type="button"
                aria-label="Xóa từ khóa tra cứu"
                onClick={() => setQuery("")}
                className="absolute right-1 top-1 inline-flex h-7 w-7 items-center justify-center rounded-[4px] text-[#5A555C] hover:bg-[#EFEEEC]"
              >
                <X size={13} aria-hidden="true" />
              </button>
            )}
          </label>

          {group === "champions" && (
            <div className="flex flex-wrap gap-1">
              {(["ALL", 1, 2, 3, 4, 5] as const).map((cost) => (
                <button
                  key={cost}
                  type="button"
                  aria-pressed={costFilter === cost}
                  onClick={() => setCostFilter(cost)}
                  className={`ctrl-num min-h-[28px] rounded-[4px] border px-2 py-0.5 text-[11px] font-semibold ${
                    costFilter === cost ? "border-[#191719] bg-[#191719] text-white" : "border-[#DEDADD] bg-white text-[#29262A] hover:border-[#191719]"
                  }`}
                >
                  {cost === "ALL" ? "Mọi giá" : `${cost}v`}
                </button>
              ))}
            </div>
          )}

          {group === "augments" && (
            <div className="flex flex-wrap gap-1">
              {(["ALL", "S", "A", "B", "C"] as const).map((tier) => (
                <button
                  key={tier}
                  type="button"
                  aria-pressed={tierFilter === tier}
                  onClick={() => setTierFilter(tier)}
                  className={`min-h-[28px] rounded-[4px] border px-2 py-0.5 text-[11px] font-semibold ${
                    tierFilter === tier ? "border-[#191719] bg-[#191719] text-white" : "border-[#DEDADD] bg-white text-[#29262A] hover:border-[#191719]"
                  }`}
                >
                  {tier === "ALL" ? "Mọi hạng" : `Tier ${tier}`}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>

      {group === "champions" && (
        <ControlTable caption="Danh sách tướng trong bản vá" columns={championColumns} rows={filteredChampions} rowKey={(r) => r.id} emptyMessage="Không tìm thấy tướng phù hợp." />
      )}
      {group === "traits" && (
        <ControlTable caption="Danh sách tộc/hệ trong bản vá" columns={traitColumns} rows={filteredTraits} rowKey={(r) => r.id} emptyMessage="Không tìm thấy tộc/hệ phù hợp." />
      )}
      {group === "augments" &&
        (filteredAugments.length === 0 ? (
          <EmptyState compact status="missing" title="Không tìm thấy lõi công nghệ phù hợp." />
        ) : (
          <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
            {filteredAugments.map((aug: AugmentInfo) => (
              <article key={aug.id} className="ctrl-surface flex items-start gap-2.5 p-2.5">
                <AssetIcon src={aug.iconUrl} name={aug.name} size="md" rounded="sm" />
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-1.5">
                    {aug.tier && (
                      <span className={`shrink-0 rounded-[2px] border px-1.5 py-0.5 text-[11px] font-bold leading-none ${TIER_BADGE[aug.tier] ?? "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]"}`}>
                        {aug.tier}
                      </span>
                    )}
                    <h3 className="truncate text-[13px] font-semibold text-[#191719]">{aug.name}</h3>
                    {aug.rarity && (
                      <span className="rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-medium text-[#5A555C]">
                        {aug.rarity}
                      </span>
                    )}
                  </div>
                  {aug.description && <p className="mt-1 text-[12px] leading-snug text-[#29262A]">{aug.description}</p>}
                </div>
              </article>
            ))}
          </div>
        ))}
    </section>
  );
}
