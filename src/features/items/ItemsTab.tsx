import { Plus, Search, Trash2 } from "lucide-react";
import AssetIcon from "../../components/ui/AssetIcon";
import type { ItemInfo } from "../../types";

export default function ItemsTab({
  componentItems,
  bagComponents,
  craftableItems,
  filteredItems,
  pinnedBisItemIds,
  itemById,
  itemQuery,
  onAddComponent,
  onRemoveBagIndex,
  onClearBag,
  onQueryChange,
}: {
  componentItems: ItemInfo[];
  bagComponents: string[];
  craftableItems: ItemInfo[];
  filteredItems: ItemInfo[];
  pinnedBisItemIds: Set<string>;
  itemById: Map<string, ItemInfo>;
  itemQuery: string;
  onAddComponent: (id: string) => void;
  onRemoveBagIndex: (idx: number) => void;
  onClearBag: () => void;
  onQueryChange: (q: string) => void;
}) {
  const componentById = new Map(componentItems.map((c) => [c.id, c]));

  return (
    <div className="space-y-2.5">
      <div className="hex-card rounded-lg p-2.5">
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-bold tracking-wide text-amber-300">
            TÚI MẢNH ĐỒ ĐANG CÓ ({bagComponents.length}/10)
          </span>
          {bagComponents.length > 0 && (
            <button
              onClick={onClearBag}
              className="flex items-center gap-1 rounded border border-slate-700 bg-slate-900 px-1.5 py-0.5 text-[10px] text-slate-300 hover:border-rose-400/50 hover:text-rose-200"
            >
              <Trash2 size={10} /> Xóa hết
            </button>
          )}
        </div>

        <div className="mt-2 grid grid-cols-5 gap-1.5">
          {componentItems.map((comp) => (
            <button
              key={comp.id}
              onClick={() => onAddComponent(comp.id)}
              title={`Thêm ${comp.name}`}
              className="flex flex-col items-center gap-1 rounded-md border border-slate-700/80 bg-slate-950/80 p-1 text-center hover:border-amber-400/70"
            >
              <div className="relative">
                <AssetIcon src={comp.iconUrl} name={comp.name} cost={3} size="md" />
                <span className="absolute -bottom-0.5 -right-0.5 flex h-3.5 w-3.5 items-center justify-center rounded-full bg-amber-500 text-slate-950">
                  <Plus size={9} />
                </span>
              </div>
              <span className="w-full truncate text-[9px] font-medium text-slate-200">
                {comp.name}
              </span>
            </button>
          ))}
        </div>

        {bagComponents.length > 0 && (
          <div className="mt-2 flex flex-wrap gap-1 border-t border-slate-800 pt-2">
            {bagComponents.map((id, idx) => {
              const comp = componentById.get(id);
              const nm = comp?.name ?? id;
              return (
                <button
                  key={`${id}-${idx}`}
                  onClick={() => onRemoveBagIndex(idx)}
                  title="Bấm để bỏ mảnh này"
                  className="inline-flex items-center gap-1 rounded border border-amber-400/50 bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-100 hover:border-rose-400/60 hover:bg-rose-500/25"
                >
                  <AssetIcon src={comp?.iconUrl} name={nm} size="xs" rounded="sm" />
                  <span>{nm} ×</span>
                </button>
              );
            })}
          </div>
        )}

        {craftableItems.length > 0 && (
          <div className="mt-2.5 space-y-1.5 border-t border-slate-800 pt-2">
            <div className="text-[11px] font-bold text-emerald-300">
              GHÉP ĐƯỢC NGAY ({craftableItems.length} trang bị):
            </div>
            {craftableItems.map((it) => {
              const isBis = pinnedBisItemIds.has(it.id);
              return (
                <div
                  key={it.id}
                  className={`flex items-center justify-between gap-2 rounded-md border px-2 py-1 text-[11px] ${
                    isBis
                      ? "border-amber-300/75 bg-amber-500/15 text-amber-100"
                      : "border-slate-800 bg-slate-950/75 text-slate-200"
                  }`}
                >
                  <div className="flex min-w-0 items-center gap-1.5">
                    <AssetIcon src={it.iconUrl} name={it.name} cost={isBis ? 5 : 2} size="sm" />
                    <span className="truncate font-bold">
                      {isBis ? "[Chuẩn bài] " : ""}
                      {it.name}
                    </span>
                  </div>
                  <div className="flex shrink-0 items-center gap-1 text-[10px] text-amber-200/90">
                    {it.recipe.map((cid, rIdx) => {
                      const cInfo = componentById.get(cid) ?? itemById.get(cid);
                      return (
                        <AssetIcon
                          key={`${cid}-${rIdx}`}
                          src={cInfo?.iconUrl}
                          name={cInfo?.name ?? cid}
                          size="xs"
                          rounded="sm"
                        />
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <div className="relative">
        <Search size={13} className="absolute left-2.5 top-2 text-amber-300/75" />
        <input
          type="text"
          value={itemQuery}
          onChange={(e) => onQueryChange(e.target.value)}
          placeholder="Tra công thức đồ (vd: Cuồng Đao, Cung Gỗ, Ấn)..."
          className="w-full rounded-md border border-slate-700/90 bg-slate-950/90 py-1.5 pl-7 pr-2.5 text-[11px] text-slate-100 placeholder-slate-500 focus:border-amber-400/80 focus:outline-none"
        />
      </div>

      <div className="space-y-1">
        {filteredItems.map((it) => (
          <div
            key={it.id}
            className="hex-card flex items-center justify-between gap-2 rounded-md px-2 py-1.5"
          >
            <div className="flex min-w-0 items-center gap-2">
              <AssetIcon src={it.iconUrl} name={it.name} cost={4} size="sm" />
              <span className="truncate text-[11px] font-bold text-slate-100">{it.name}</span>
            </div>
            <div className="flex shrink-0 items-center gap-1 text-[10px] text-amber-200/90">
              {it.recipe.map((cid, rIdx) => {
                const cInfo = componentById.get(cid) ?? itemById.get(cid);
                return (
                  <AssetIcon
                    key={`${cid}-${rIdx}`}
                    src={cInfo?.iconUrl}
                    name={cInfo?.name ?? cid}
                    size="xs"
                    rounded="sm"
                  />
                );
              })}
              <span>{it.recipeNames.join(" + ")}</span>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
