import { Check, Copy, Grid, KeyRound, PinOff } from "lucide-react";
import AssetIcon, { TIER_BADGE, costBorderClass } from "../../components/ui/AssetIcon";
import type {
  AugmentInfo,
  ChampionInfo,
  CompUnit,
  ItemInfo,
  MetaComp,
  TraitInfo,
} from "../../types";
import { formatViStyle, type TraitSummary } from "./CompsTab";

export default function PinnedCompCard({
  pinnedComp,
  pinnedTraits,
  pinnedUnlocks,
  championByApi,
  itemById,
  augmentByName,
  traitByName,
  showBoard,
  copiedSlug,
  copiedCodeSlug,
  onToggleBoard,
  onPin,
  onCopySummary,
  onCopyTeamCode,
}: {
  pinnedComp: MetaComp;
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
}) {
  const sortedCoreUnits = [...pinnedComp.coreUnits].sort(
    (a, b) => b.items.length - a.items.length || b.cost - a.cost,
  );

  return (
    <div className="hex-card-gold rounded-lg p-2.5">
      <div className="flex items-center justify-between gap-1.5">
        <div className="flex min-w-0 items-center gap-1.5">
          <span
            className={`rounded border px-1.5 py-0.5 text-[11px] font-extrabold ${
              TIER_BADGE[pinnedComp.tier] ?? "border-slate-600 bg-slate-800 text-slate-200"
            }`}
          >
            {pinnedComp.tier}
          </span>
          <span className="truncate text-[13px] font-bold text-amber-100">
            {pinnedComp.title}
          </span>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {pinnedComp.teamPlannerCode && (
            <button
              onClick={() => onCopyTeamCode(pinnedComp)}
              title={`Copy mã Team Planner (${pinnedComp.teamPlannerCode})`}
              className="flex items-center gap-1 rounded border border-amber-400/50 bg-amber-500/20 px-2 py-0.5 text-[10px] font-semibold text-amber-100 hover:bg-amber-500/35"
            >
              {copiedCodeSlug === pinnedComp.slug ? (
                <>
                  <Check size={11} className="text-emerald-300" />
                  <span>Đã copy</span>
                </>
              ) : (
                <>
                  <KeyRound size={11} />
                  <span>Team Code</span>
                </>
              )}
            </button>
          )}
          <button
            onClick={onToggleBoard}
            title="Ẩn/Hiện bàn cờ 7x4"
            className={`rounded border p-1 text-[10px] ${
              showBoard
                ? "border-amber-400/60 bg-amber-500/25 text-amber-100"
                : "border-slate-700 bg-slate-900 text-slate-300"
            }`}
          >
            <Grid size={12} />
          </button>
          <button
            onClick={() => onCopySummary(pinnedComp)}
            title="Sao chép tóm tắt đội hình"
            className="rounded border border-slate-700 bg-slate-900 p-1 text-slate-300 hover:border-cyan-400/50 hover:text-cyan-200"
          >
            {copiedSlug === pinnedComp.slug ? (
              <Check size={12} className="text-emerald-300" />
            ) : (
              <Copy size={12} />
            )}
          </button>
          <button
            onClick={() => onPin(null)}
            className="flex items-center gap-0.5 rounded border border-slate-700 bg-slate-900 px-1.5 py-0.5 text-[10px] text-slate-300 hover:border-rose-400/60 hover:text-rose-200"
          >
            <PinOff size={10} /> Bỏ
          </button>
        </div>
      </div>

      <div className="mt-1 text-[11px] text-slate-300">
        {formatViStyle(pinnedComp.style)} · {pinnedComp.difficulty}
      </div>

      {pinnedTraits.length > 0 && (
        <div className="mt-2 flex flex-wrap gap-1">
          {pinnedTraits.map((tr) => (
            <span
              key={tr.name}
              className={`inline-flex items-center gap-1 rounded border px-1.5 py-0.5 text-[10px] font-semibold ${
                tr.activeTierIdx >= 2
                  ? "border-amber-400/70 bg-amber-500/20 text-amber-100"
                  : tr.activeTierIdx >= 0
                    ? "border-cyan-400/55 bg-cyan-500/15 text-cyan-100"
                    : "border-slate-700 bg-slate-900/80 text-slate-400"
              }`}
            >
              <AssetIcon
                src={tr.iconUrl ?? traitByName.get(tr.name)?.iconUrl}
                name={tr.name}
                size="xs"
                rounded="sm"
              />
              <span>
                {tr.count} {tr.name}
              </span>
            </span>
          ))}
        </div>
      )}

      {showBoard && (
        <BoardPortraitGrid units={pinnedComp.coreUnits} championByApi={championByApi} />
      )}

      <div className="mt-2 grid grid-cols-2 gap-1.5">
        {sortedCoreUnits.map((u, idx) => {
          const champ = championByApi.get(u.apiName.toLowerCase());
          return (
            <div
              key={`${u.apiName}-${idx}`}
              className={`flex items-center gap-1.5 rounded-md border bg-slate-950/80 px-1.5 py-1 ${costBorderClass(
                u.cost,
              )}`}
            >
              <AssetIcon src={champ?.iconUrl} name={u.name} cost={u.cost} size="md" />
              <div className="min-w-0 flex-1">
                <div className="truncate text-[11px] font-bold text-slate-100">
                  {u.stars === 3 ? "3s " : ""}
                  {u.name}
                </div>
                {u.items.length > 0 ? (
                  <div className="mt-0.5 flex items-center gap-1">
                    {u.items.map((it, itemIdx) => {
                      const info = itemById.get(it.id);
                      const tip =
                        info && info.recipeNames.length === 2
                          ? `${it.name} (${info.recipeNames.join(" + ")})`
                          : it.name;
                      return (
                        <AssetIcon
                          key={`${it.id}-${itemIdx}`}
                          src={info?.iconUrl}
                          name={tip}
                          cost={5}
                          size="xs"
                          rounded="sm"
                        />
                      );
                    })}
                  </div>
                ) : (
                  <div className="truncate text-[9px] text-slate-400">
                    {champ?.traits.join(" / ") ?? `${u.cost} vàng`}
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>

      {pinnedComp.earlyUnits.length > 0 && (
        <div className="mt-2 flex flex-wrap items-center gap-1 rounded bg-slate-950/70 px-2 py-1 text-[10px]">
          <span className="font-semibold text-cyan-300">Giữ máu đầu trận:</span>
          {pinnedComp.earlyUnits.map((u, i) => {
            const ch = championByApi.get(u.apiName.toLowerCase());
            return (
              <span key={`${u.apiName}-${i}`} className="inline-flex items-center gap-1 text-slate-200">
                <AssetIcon src={ch?.iconUrl} name={u.name} cost={u.cost} size="xs" />
                <span>{u.name}</span>
              </span>
            );
          })}
        </div>
      )}

      {pinnedComp.augments.length > 0 && (
        <div className="mt-2 flex flex-wrap items-center gap-1 text-[10px]">
          <span className="font-semibold text-amber-300">Lõi ưu tiên:</span>
          {pinnedComp.augments.slice(0, 4).map((augName) => (
            <span
              key={augName}
              className="inline-flex items-center gap-1 rounded border border-slate-700/80 bg-slate-950/75 px-1.5 py-0.5 text-slate-200"
            >
              <AssetIcon src={augmentByName.get(augName)?.iconUrl} name={augName} size="xs" rounded="sm" />
              <span>{augName}</span>
            </span>
          ))}
        </div>
      )}

      {pinnedUnlocks.length > 0 && (
        <div className="mt-2 space-y-0.5 rounded border border-amber-500/30 bg-amber-950/35 px-2 py-1 text-[10px] text-amber-100">
          {pinnedUnlocks.map((un) => (
            <div key={un.id}>
              <span className="font-bold text-amber-300">Mở khóa {un.name}: </span>
              <span>{un.hint}</span>
            </div>
          ))}
        </div>
      )}

      {pinnedComp.tips.length > 0 && (
        <div className="mt-2 space-y-0.5 border-t border-amber-500/25 pt-1.5 text-[10px] text-slate-200">
          {pinnedComp.tips.slice(0, 2).map((t, idx) => (
            <div key={idx}>
              <span className="font-bold text-amber-300">{t.stage}: </span>
              <span>{t.tip}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function BoardPortraitGrid({
  units,
  championByApi,
}: {
  units: CompUnit[];
  championByApi: Map<string, ChampionInfo>;
}) {
  const bySlot = new Map<number, CompUnit>();
  for (const u of units) {
    if (u.boardIndex !== null && u.boardIndex >= 0 && u.boardIndex < 28) bySlot.set(u.boardIndex, u);
  }
  return (
    <div className="mt-2 rounded-md border border-amber-400/25 bg-slate-950/85 p-2">
      <div className="mb-1.5 flex items-center justify-between text-[10px] text-slate-400">
        <span>BÀN CỜ ĐỘI HÌNH 7x4 (Hàng trên = Tuyến đầu)</span>
        <span className="text-amber-300">Chấm vàng = Cầm đồ chuẩn</span>
      </div>
      <div className="space-y-1">
        {[0, 1, 2, 3].map((row) => (
          <div key={row} className={`grid grid-cols-7 gap-1 ${row % 2 === 1 ? "pl-3" : "pr-3"}`}>
            {[0, 1, 2, 3, 4, 5, 6].map((col) => {
              const u = bySlot.get(row * 7 + col);
              if (!u) return <div key={col} className="h-8 rounded border border-slate-800/80 bg-slate-900/45" />;
              const champ = championByApi.get(u.apiName.toLowerCase());
              const tip = `${u.name}${u.items.length > 0 ? ` (${u.items.map((i) => i.name).join(", ")})` : ""}`;
              return (
                <div key={col} title={tip} className="relative flex h-8 items-center justify-center">
                  <AssetIcon src={champ?.iconUrl} name={tip} cost={u.cost} size="md" className="h-8 w-full" />
                  {u.items.length > 0 && (
                    <span className="absolute -top-0.5 -right-0.5 h-2 w-2 rounded-full border border-slate-950 bg-amber-300" />
                  )}
                </div>
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
}
