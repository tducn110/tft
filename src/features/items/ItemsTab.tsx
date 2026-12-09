import { useMemo, useState } from "react";
import { Plus, Search, Trash2, X } from "lucide-react";
import AssetIcon from "../../components/ui/AssetIcon";
import {
  DataStatusBadge,
  EmptyState,
} from "../../components/ui/ControlPrimitives";
import type { ItemInfo } from "../../types";

export interface ItemsTabProps {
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
}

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
}: ItemsTabProps) {
  const [confirmClear, setConfirmClear] = useState(false);

  const componentById = useMemo(
    () => new Map(componentItems.map((c) => [c.id, c])),
    [componentItems],
  );
  const bagCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const id of bagComponents) {
      counts.set(id, (counts.get(id) ?? 0) + 1);
    }
    return counts;
  }, [bagComponents]);

  return (
    <div aria-label="Ghép trang bị" className="space-y-3">
      <section className="ctrl-surface p-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="ctrl-card-title">
              Túi mảnh trang bị{" "}
              <span className="ctrl-num text-[#5A555C]">
                ({bagComponents.length}/10)
              </span>
            </h2>
            <DataStatusBadge
              status="manual"
              label="Nhập thủ công — không đọc qua OCR"
            />
          </div>

          {bagComponents.length > 0 &&
            (confirmClear ? (
              <div
                role="group"
                aria-label="Xác nhận xóa túi mảnh trang bị"
                className="flex items-center gap-1.5"
              >
                <button
                  type="button"
                  onClick={() => {
                    onClearBag();
                    setConfirmClear(false);
                  }}
                  className="ctrl-btn ctrl-btn-primary"
                >
                  Xác nhận xóa
                </button>
                <button
                  type="button"
                  onClick={() => setConfirmClear(false)}
                  className="ctrl-btn"
                >
                  Hủy
                </button>
              </div>
            ) : (
              <button
                type="button"
                onClick={() => setConfirmClear(true)}
                className="ctrl-btn"
              >
                <Trash2 size={13} aria-hidden="true" />
                <span>Xóa hết</span>
              </button>
            ))}
        </div>

        <p className="mt-1 text-[12px] text-[#5A555C]">
          Chọn mảnh đồ bạn đang có để lọc trang bị ghép được ngay. Trang bị
          chuẩn của bài đang ghim được ưu tiên lên đầu.
        </p>

        <div className="mt-2.5 grid grid-cols-3 gap-1.5 sm:grid-cols-5">
          {componentItems.map((comp) => {
            const count = bagCounts.get(comp.id) ?? 0;
            const atLimit = bagComponents.length >= 10;
            return (
              <button
                key={comp.id}
                type="button"
                disabled={atLimit}
                onClick={() => {
                  setConfirmClear(false);
                  onAddComponent(comp.id);
                }}
                aria-label={`Thêm mảnh ${comp.name}${count > 0 ? ` (đang có ${count})` : ""}`}
                title={`Thêm ${comp.name}`}
                className={`relative flex min-h-[58px] flex-col items-center justify-center gap-1 rounded-[4px] border p-1.5 text-center transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${
                  count > 0
                    ? "border-[#191719] bg-[#F5F3F0]"
                    : "border-[#DEDADD] bg-white hover:border-[#191719]"
                }`}
              >
                {count > 0 && (
                  <span className="ctrl-num absolute right-1 top-1 rounded-[2px] bg-[#B82035] px-1 text-[11px] font-bold leading-tight text-white">
                    {count}
                  </span>
                )}
                <div className="relative">
                  <AssetIcon
                    src={comp.iconUrl}
                    name={comp.name}
                    cost={3}
                    size="md"
                  />
                  <span
                    aria-hidden="true"
                    className="absolute -bottom-1 -right-1 flex h-4 w-4 items-center justify-center rounded-full border border-white bg-[#191719] text-white"
                  >
                    <Plus size={10} />
                  </span>
                </div>
                <span className="w-full truncate text-[11px] font-medium text-[#191719]">
                  {comp.name}
                </span>
              </button>
            );
          })}
        </div>

        {bagComponents.length > 0 && (
          <div className="mt-2.5 flex flex-wrap gap-1.5 border-t border-[#DEDADD] pt-2.5">
            {bagComponents.map((id, idx) => {
              const comp = componentById.get(id);
              const nm = comp?.name ?? id;
              return (
                <button
                  key={`${id}-${idx}`}
                  type="button"
                  onClick={() => onRemoveBagIndex(idx)}
                  aria-label={`Bỏ mảnh ${nm}`}
                  title="Bấm để bỏ mảnh này"
                  className="inline-flex min-h-[28px] items-center gap-1.5 rounded-[4px] border border-[#191719] bg-[#191719] px-2 py-1 text-[11px] font-semibold text-white hover:bg-[#B82035] hover:border-[#B82035]"
                >
                  <AssetIcon
                    src={comp?.iconUrl}
                    name={nm}
                    size="xs"
                    rounded="sm"
                  />
                  <span>{nm}</span>
                  <X size={11} aria-hidden="true" />
                </button>
              );
            })}
          </div>
        )}

        <div className="mt-3 border-t border-[#DEDADD] pt-2.5">
          {bagComponents.length < 2 ? (
            <EmptyState
              compact
              status="manual"
              title="Cần tối thiểu 2 mảnh đồ để ghép trang bị"
              description="Bấm vào các mảnh trang bị ở trên để xem danh sách trang bị ghép được ngay."
            />
          ) : craftableItems.length === 0 ? (
            <EmptyState
              compact
              status="missing"
              title="Chưa có trang bị ghép được từ các mảnh hiện tại"
              description="Thử thêm mảnh khác hoặc kiểm tra công thức bên dưới."
            />
          ) : (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-[0.03em] text-[#2C563D]">
                <span>Ghép được ngay</span>
                <span className="ctrl-num">
                  {craftableItems.length} trang bị
                </span>
              </div>
              {craftableItems.map((it) => {
                const isBis = pinnedBisItemIds.has(it.id);
                return (
                  <div
                    key={it.id}
                    className={`flex flex-wrap items-center justify-between gap-2 rounded-[4px] border px-2.5 py-1.5 text-[12px] ${
                      isBis
                        ? "border-[#E6B3BC] border-l-[3px] border-l-[#B82035] bg-[#FBEAEC]/40 text-[#191719]"
                        : "border-[#DEDADD] bg-white text-[#191719]"
                    }`}
                  >
                    <div className="flex min-w-0 items-center gap-2">
                      <AssetIcon
                        src={it.iconUrl}
                        name={it.name}
                        cost={isBis ? 5 : 3}
                        size="sm"
                      />
                      <span className="truncate font-semibold">{it.name}</span>
                      {isBis && (
                        <span className="shrink-0 rounded-[2px] bg-[#B82035] px-1.5 py-0.5 text-[11px] font-bold leading-none text-white">
                          Chuẩn bài
                        </span>
                      )}
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5 text-[11px] text-[#5A555C]">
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
                );
              })}
            </div>
          )}
        </div>
      </section>

      <section className="ctrl-surface p-3">
        <div className="mb-2 flex items-center justify-between gap-2">
          <h3 className="ctrl-card-title">Tra cứu công thức trang bị</h3>
          <span className="ctrl-num text-[11px] font-semibold text-[#5A555C]">
            {filteredItems.length} công thức
          </span>
        </div>

        <label className="relative block">
          <Search
            size={14}
            aria-hidden="true"
            className="pointer-events-none absolute left-2.5 top-2.5 text-[#5A555C]"
          />
          <input
            id="item-recipe-search"
            name="itemQuery"
            aria-label="Tra cứu công thức trang bị"
            type="text"
            value={itemQuery}
            onChange={(e) => onQueryChange(e.target.value)}
            placeholder="Tra công thức đồ (vd: Cuồng Đao, Cung Gỗ, Ấn)..."
            className="ctrl-input w-full pl-8 pr-8"
          />
          {itemQuery && (
            <button
              type="button"
              aria-label="Xóa từ khóa tìm trang bị"
              onClick={() => onQueryChange("")}
              className="absolute right-1 top-1 inline-flex h-7 w-7 items-center justify-center rounded-[4px] text-[#5A555C] hover:bg-[#EFEEEC] hover:text-[#191719]"
            >
              <X size={13} aria-hidden="true" />
            </button>
          )}
        </label>

        {filteredItems.length === 0 ? (
          <EmptyState
            compact
            status="missing"
            className="mt-2.5"
            title="Không tìm thấy công thức phù hợp."
            description="Thử tìm theo tên trang bị hoàn chỉnh hoặc tên mảnh thành phần."
          />
        ) : (
          <div className="mt-2.5 divide-y divide-[#DEDADD] rounded-[4px] border border-[#DEDADD] bg-white">
            {filteredItems.map((it) => {
              const isBis = pinnedBisItemIds.has(it.id);
              return (
                <div
                  key={it.id}
                  className="flex flex-wrap items-center justify-between gap-2 px-2.5 py-2 hover:bg-[#F5F3F0]"
                >
                  <div className="flex min-w-0 items-center gap-2">
                    <AssetIcon
                      src={it.iconUrl}
                      name={it.name}
                      cost={isBis ? 5 : 4}
                      size="sm"
                    />
                    <span className="truncate text-[12px] font-semibold text-[#191719]">
                      {it.name}
                    </span>
                    {isBis && (
                      <span className="shrink-0 rounded-[2px] border border-[#E6B3BC] bg-[#FBEAEC] px-1.5 py-0.5 text-[11px] font-semibold leading-none text-[#821629]">
                        Chuẩn bài
                      </span>
                    )}
                  </div>
                  <div className="flex shrink-0 items-center gap-1.5 text-[11px] text-[#5A555C]">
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
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
