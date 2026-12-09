import {
  BookOpen, Check, Copy, Grid, KeyRound, Pin, PinOff, Shield, Sparkles, Swords,
} from "lucide-react";
import AssetIcon, { TIER_BADGE } from "../../components/ui/AssetIcon";
import { BoardHexCell, ChampionTile, ItemTile, TraitBadge } from "../../components/ui/ControlPrimitives";
import type { AugmentInfo, ChampionInfo, CompUnit, ItemInfo, MetaComp, TraitInfo } from "../../types";
import { formatViStyle, type TraitSummary } from "./CompsTab";

export interface PinnedCompCardProps {
  pinnedComp: MetaComp;
  isPinned: boolean;
  pinnedTraits: TraitSummary[];
  pinnedUnlocks: { id: string; name: string; hint: string }[];
  championByApi: Map<string, ChampionInfo>;
  itemById: Map<string, ItemInfo>;
  augmentByName: Map<string, AugmentInfo>;
  traitByName: Map<string, TraitInfo>;
  showBoard: boolean;
  copiedSlug: string | null;
  copiedCodeSlug: string | null;
  onToggleBoard: () => void;
  onPin: (slug: string | null) => void;
  onCopySummary: (comp: MetaComp) => void;
  onCopyTeamCode: (comp: MetaComp) => void;
  onCompare?: (slug: string) => void;
}

function unitRoleLabel(unit: CompUnit): string | null {
  if (unit.items.length > 0) return "Chủ lực";
  if (unit.boardIndex !== null && unit.boardIndex >= 0 && unit.boardIndex < 14) return "Tuyến đầu";
  return null;
}

export default function PinnedCompCard({
  pinnedComp, isPinned, pinnedTraits, pinnedUnlocks, championByApi, itemById,
  augmentByName, traitByName, showBoard, copiedSlug, copiedCodeSlug,
  onToggleBoard, onPin, onCopySummary, onCopyTeamCode, onCompare,
}: PinnedCompCardProps) {
  const sortedCoreUnits = [...pinnedComp.coreUnits].sort(
    (a, b) => b.items.length - a.items.length || b.cost - a.cost,
  );
  const carryUnits = sortedCoreUnits.filter((u) => u.items.length > 0);
  const tierCls = TIER_BADGE[pinnedComp.tier] ?? "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]";

  return (
    <article
      className={`rounded-[4px] border bg-white p-3 shadow-[var(--ctrl-shadow-subtle)] ${
        isPinned ? "border-[#E6B3BC] border-l-[3px] border-l-[#B82035]" : "border-[#DEDADD]"
      }`}
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-1.5">
            <span className={`shrink-0 rounded-[2px] border px-1.5 py-0.5 text-[11px] font-bold leading-none ${tierCls}`}>
              {pinnedComp.tier}
            </span>
            <h3 className="truncate text-[15px] font-bold text-[#191719]">{pinnedComp.title}</h3>
            {isPinned && (
              <span className="rounded-[2px] bg-[#FBEAEC] px-1.5 py-0.5 text-[11px] font-semibold leading-none text-[#821629]">
                Đang ghim
              </span>
            )}
          </div>
          <div className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-[12px] text-[#5A555C]">
            <span>{formatViStyle(pinnedComp.style)}</span>
            <span aria-hidden="true">·</span>
            <span>{pinnedComp.difficulty || "Chưa phân loại"}</span>
            <span aria-hidden="true">·</span>
            <span className="ctrl-num font-medium text-[#29262A]">
              {pinnedComp.coreUnits.length} tướng cốt lõi
            </span>
            <span
              title="Dữ liệu tham khảo tĩnh từ bộ dữ liệu bản vá, không phải tỷ lệ thắng trực tiếp."
              className="inline-flex items-center gap-1 rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-1.5 py-0.5 text-[11px] font-medium text-[#5A555C]"
            >
              <BookOpen size={11} aria-hidden="true" />
              <span>Dữ liệu danh mục tĩnh</span>
            </span>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {pinnedComp.teamPlannerCode && (
            <button
              type="button"
              onClick={() => onCopyTeamCode(pinnedComp)}
              aria-label={`Sao chép mã Team Planner của ${pinnedComp.title}`}
              title={`Copy mã Team Planner (${pinnedComp.teamPlannerCode})`}
              className={`ctrl-btn ${copiedCodeSlug === pinnedComp.slug ? "ctrl-btn-dark" : ""}`}
            >
              {copiedCodeSlug === pinnedComp.slug ? <Check size={13} aria-hidden="true" /> : <KeyRound size={13} aria-hidden="true" />}
              <span>{copiedCodeSlug === pinnedComp.slug ? "Đã copy" : "Team Code"}</span>
            </button>
          )}
          <button
            type="button"
            onClick={onToggleBoard}
            aria-label="Ẩn/Hiện bàn cờ 7x4"
            aria-pressed={showBoard}
            title="Ẩn/Hiện bàn cờ 7x4"
            className={`ctrl-btn ${showBoard ? "ctrl-btn-dark" : ""}`}
          >
            <Grid size={13} aria-hidden="true" />
            <span className="hidden sm:inline">Bàn cờ</span>
          </button>
          <button
            type="button"
            onClick={() => onCopySummary(pinnedComp)}
            aria-label={`Sao chép tóm tắt đội hình ${pinnedComp.title}`}
            title="Sao chép tóm tắt đội hình"
            className="ctrl-btn"
          >
            {copiedSlug === pinnedComp.slug
              ? <Check size={13} aria-hidden="true" className="text-[#2C563D]" />
              : <Copy size={13} aria-hidden="true" />}
            <span className="hidden sm:inline">{copiedSlug === pinnedComp.slug ? "Đã chép" : "Tóm tắt"}</span>
          </button>
          {onCompare && (
            <button
              type="button"
              onClick={() => onCompare(pinnedComp.slug)}
              aria-label={`So sánh ${pinnedComp.title} với đội hình khác`}
              className="ctrl-btn"
            >
              <Swords size={13} aria-hidden="true" />
              <span>So sánh</span>
            </button>
          )}
          <button
            type="button"
            onClick={() => onPin(isPinned ? null : pinnedComp.slug)}
            aria-label={`${isPinned ? "Bỏ ghim" : "Ghim bài"} ${pinnedComp.title}`}
            aria-pressed={isPinned}
            className={`ctrl-btn ${isPinned ? "ctrl-btn-dark" : "ctrl-btn-primary"}`}
          >
            {isPinned ? <PinOff size={13} aria-hidden="true" /> : <Pin size={13} aria-hidden="true" />}
            <span>{isPinned ? "Bỏ ghim" : "Ghim bài"}</span>
          </button>
        </div>
      </div>

      {pinnedTraits.length > 0 && (
        <div aria-label="Tộc hệ kích hoạt" className="mt-2.5 flex flex-wrap gap-1.5">
          {pinnedTraits.map((tr) => {
            const info = traitByName.get(tr.name);
            return (
              <TraitBadge
                key={tr.name}
                name={tr.name}
                iconUrl={tr.iconUrl ?? info?.iconUrl}
                count={tr.count}
                breakpoints={info?.breakpoints}
                activeTierIndex={tr.activeTierIdx}
              />
            );
          })}
        </div>
      )}

      {showBoard && (
        <ReferenceBoardGrid units={pinnedComp.coreUnits} championByApi={championByApi} itemById={itemById} />
      )}

      <div className="mt-3">
        <div className="mb-1.5 flex items-center justify-between text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">
          <span>Đội hình cốt lõi</span>
          <span className="ctrl-num">{sortedCoreUnits.length} tướng</span>
        </div>
        <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
          {sortedCoreUnits.map((u, idx) => {
            const champ = championByApi.get(u.apiName.toLowerCase());
            const items = u.items.map((it) => {
              const info = itemById.get(it.id);
              const tip = info && info.recipeNames.length === 2 ? `${it.name} (${info.recipeNames.join(" + ")})` : it.name;
              return { id: it.id, name: tip, iconUrl: info?.iconUrl };
            });
            return (
              <ChampionTile
                key={`${u.apiName}-${idx}`}
                name={u.name}
                iconUrl={champ?.iconUrl}
                cost={u.cost}
                stars={u.stars}
                role={unitRoleLabel(u)}
                subtitle={champ?.traits.join(" / ") ?? `${u.cost} vàng`}
                items={items}
                selected={u.items.length > 0}
              />
            );
          })}
        </div>
      </div>

      {carryUnits.length > 0 && (
        <div className="mt-3 rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] p-2.5">
          <div className="mb-1.5 flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">
            <Sparkles size={12} aria-hidden="true" className="text-[#B82035]" />
            <span>Trang bị chuẩn ưu tiên (BiS)</span>
          </div>
          <div className="space-y-1.5">
            {carryUnits.map((u, idx) => (
              <div key={`${u.apiName}-bis-${idx}`} className="flex flex-wrap items-center gap-1.5">
                <span className="min-w-[84px] text-[12px] font-semibold text-[#191719]">{u.name}</span>
                <div className="flex flex-wrap gap-1">
                  {u.items.map((it, itemIdx) => {
                    const info = itemById.get(it.id);
                    return (
                      <ItemTile
                        key={`${it.id}-${itemIdx}`}
                        name={it.name}
                        iconUrl={info?.iconUrl}
                        recipeNames={info?.recipeNames}
                        compact
                        highlighted={idx === 0}
                      />
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {pinnedComp.earlyUnits.length > 0 && (
        <div className="mt-3 rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC]/70 px-2.5 py-2">
          <div className="mb-1.5 flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">
            <Shield size={12} aria-hidden="true" className="text-[#29262A]" />
            <span>Giữ máu đầu trận</span>
          </div>
          <div className="flex flex-wrap gap-1.5">
            {pinnedComp.earlyUnits.map((u, i) => {
              const ch = championByApi.get(u.apiName.toLowerCase());
              return (
                <span
                  key={`${u.apiName}-${i}`}
                  className="inline-flex items-center gap-1.5 rounded-[4px] border border-[#DEDADD] bg-white px-2 py-1 text-[12px] font-medium text-[#191719]"
                >
                  <AssetIcon src={ch?.iconUrl} name={u.name} cost={u.cost} size="xs" />
                  <span>{u.name}</span>
                  <span className="ctrl-num text-[11px] text-[#5A555C]">{u.cost}v</span>
                </span>
              );
            })}
          </div>
        </div>
      )}

      {pinnedComp.augments.length > 0 && (
        <div className="mt-3">
          <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">
            Lõi công nghệ ưu tiên
          </div>
          <div className="flex flex-wrap gap-1.5">
            {pinnedComp.augments.slice(0, 6).map((augName) => {
              const info = augmentByName.get(augName);
              return (
                <span
                  key={augName}
                  title={info?.description || augName}
                  className="inline-flex items-center gap-1.5 rounded-[4px] border border-[#DEDADD] bg-white px-2 py-1 text-[12px] font-medium text-[#191719]"
                >
                  <AssetIcon src={info?.iconUrl} name={augName} size="xs" rounded="sm" />
                  <span>{augName}</span>
                  {info?.tier && (
                    <span className={`rounded-[2px] border px-1 py-0.5 text-[11px] font-bold leading-none ${TIER_BADGE[info.tier] ?? "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]"}`}>
                      {info.tier}
                    </span>
                  )}
                </span>
              );
            })}
          </div>
        </div>
      )}

      {pinnedUnlocks.length > 0 && (
        <div className="mt-3 space-y-1 rounded-[4px] border border-[#E4CFAB] border-l-[3px] border-l-[#B27B28] bg-[#FAF3E6] px-2.5 py-2 text-[12px] text-[#29262A]">
          <div className="text-[11px] font-semibold uppercase tracking-[0.03em] text-[#7D5415]">
            Điều kiện mở khóa tướng
          </div>
          {pinnedUnlocks.map((un) => (
            <div key={un.id}>
              <span className="font-semibold text-[#191719]">Mở khóa {un.name}: </span>
              <span>{un.hint}</span>
            </div>
          ))}
        </div>
      )}

      {pinnedComp.tips.length > 0 && (
        <div className="mt-3 space-y-1.5 border-t border-[#DEDADD] pt-2.5">
          <div className="text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">
            Gợi ý vận hành theo vòng
          </div>
          {pinnedComp.tips.map((t, idx) => (
            <div key={idx} className="flex items-start gap-2 text-[12px] text-[#29262A]">
              <span className="ctrl-num shrink-0 rounded-[2px] bg-[#191719] px-1.5 py-0.5 text-[11px] font-semibold text-white">
                {t.stage}
              </span>
              <span className="leading-snug">{t.tip}</span>
            </div>
          ))}
        </div>
      )}
    </article>
  );
}

function ReferenceBoardGrid({
  units, championByApi, itemById,
}: {
  units: CompUnit[];
  championByApi: Map<string, ChampionInfo>;
  itemById: Map<string, ItemInfo>;
}) {
  const bySlot = new Map<number, CompUnit>();
  for (const u of units) {
    if (u.boardIndex !== null && u.boardIndex >= 0 && u.boardIndex < 28) bySlot.set(u.boardIndex, u);
  }
  return (
    <div className="mt-3 rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] p-2.5">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2 text-[11px] text-[#5A555C]">
        <span className="font-semibold uppercase tracking-[0.03em] text-[#29262A]">
          Bàn cờ mẫu 7x4 (Hàng 1–2: Tuyến đầu)
        </span>
        <span className="inline-flex items-center gap-2">
          <span className="inline-flex items-center gap-1">
            <span className="rounded-[2px] bg-[#B82035] px-1 text-[11px] font-bold text-white">C</span>
            <span>Chủ lực</span>
          </span>
          <span className="inline-flex items-center gap-1">
            <span className="rounded-[2px] bg-[#191719] px-1 text-[11px] font-bold text-white">T</span>
            <span>Tuyến đầu</span>
          </span>
        </span>
      </div>
      <div className="space-y-1">
        {[0, 1, 2, 3].map((row) => (
          <div key={row} className={`grid grid-cols-7 gap-1 ${row % 2 === 1 ? "pl-3" : "pr-3"}`}>
            {[0, 1, 2, 3, 4, 5, 6].map((col) => {
              const index = row * 7 + col;
              const u = bySlot.get(index);
              const champ = u ? championByApi.get(u.apiName.toLowerCase()) : undefined;
              const isCarry = Boolean(u && u.items.length > 0);
              const role = u ? (isCarry ? "C" : row <= 1 ? "T" : null) : null;
              const items = u
                ? u.items.map((it) => ({ id: it.id, name: it.name, iconUrl: itemById.get(it.id)?.iconUrl }))
                : [];
              return (
                <BoardHexCell
                  key={index}
                  index={index}
                  championName={u?.name ?? null}
                  iconUrl={champ?.iconUrl}
                  cost={u?.cost ?? null}
                  stars={u?.stars ?? 0}
                  items={items}
                  role={role}
                  isCarry={isCarry}
                  occupied={Boolean(u)}
                />
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
}
