import { useMemo, useState } from "react";
import { RefreshCw, User, Users } from "lucide-react";
import {
  DataStatusBadge,
  RecommendationCard,
} from "../../components/ui/ControlPrimitives";
import {
  deriveDecisionRecommendations,
  type DecisionPriority,
  type NormalizedGameState,
} from "../../lib/dataState";
import type { OverlaySnapshot } from "../../types";

export interface DecisionWorkspaceProps {
  snapshot: OverlaySnapshot;
  normalized: NormalizedGameState;
  statusMsg: string | null;
  riotSyncing: boolean;
  bagComponents?: string[];
  craftableItems?: { id: string; name: string; isBis: boolean }[];
  onOpenOpponents: () => void;
  onOpenRiotPanel: () => void;
  onSyncRiot: () => void;
}

type PriorityFilter = "all" | DecisionPriority;

export default function DecisionWorkspace({
  snapshot,
  normalized,
  statusMsg,
  riotSyncing,
  bagComponents = [],
  craftableItems = [],
  onOpenOpponents,
  onOpenRiotPanel,
  onSyncRiot,
}: DecisionWorkspaceProps) {
  const [filter, setFilter] = useState<PriorityFilter>("all");
  const mergedOpponents = normalized.opponents.items;

  const recommendations = useMemo(
    () =>
      deriveDecisionRecommendations(
        snapshot,
        snapshot.pinnedComp,
        { opponentEntries: mergedOpponents, bagComponents, craftableItems },
        { statusMsg, opponentEntries: mergedOpponents },
      ),
    [snapshot, mergedOpponents, bagComponents, craftableItems, statusMsg],
  );

  const visibleRecs = useMemo(
    () => (filter === "all" ? recommendations : recommendations.filter((r) => r.priority === filter)),
    [recommendations, filter],
  );

  const highCount = recommendations.filter((r) => r.priority === "high").length;
  const contestedCount = mergedOpponents.filter((o) => !o.isSelf && o.contested).length;

  return (
    <section aria-label="03 — Hỗ trợ quyết định" className="space-y-3">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="ctrl-h2 text-[15px]">03 — Hỗ trợ quyết định</h2>
            <DataStatusBadge status={normalized.globalStatus} />
          </div>
          <p className="mt-0.5 text-[12px] text-[#5A555C]">
            Khuyến nghị theo đúng dữ liệu trực tiếp (Vàng, Cấp, Máu, Cửa hàng, Bàn cờ) và ghi chú soi nhà — không bịa tỷ lệ thắng hay sức mạnh giao tranh.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={onOpenOpponents}
            className="ctrl-btn min-h-[28px] px-2.5 text-[11px]"
          >
            <Users size={12} aria-hidden="true" />
            <span>
              Soi nhà ({contestedCount > 0 ? `${contestedCount} trùng bài` : "chưa ghi chú"})
            </span>
          </button>
        </div>
      </div>

      {!snapshot.state.connected && (
        <div className="ctrl-surface flex flex-wrap items-center justify-between gap-2 p-3">
          <div className="min-w-0 text-[12px] text-[#29262A]">
            <strong className="text-[#191719]">
              Đang chờ trận Đấu Trường Chân Lý cho {normalized.player.riotId} ({normalized.player.region.toUpperCase()}).
            </strong>{" "}
            Vào trận để đọc Live Client API + OCR tự động, hoặc đồng bộ Riot Games API.
          </div>
          <div className="flex shrink-0 flex-wrap items-center gap-1.5">
            <button
              type="button"
              disabled={riotSyncing}
              onClick={onSyncRiot}
              className="ctrl-btn ctrl-btn-primary min-h-[28px] px-2.5 text-[11px]"
            >
              <RefreshCw size={12} aria-hidden="true" className={riotSyncing ? "animate-spin" : ""} />
              <span>{riotSyncing ? "Đang đồng bộ..." : "Đồng bộ Riot API"}</span>
            </button>
            <button
              type="button"
              onClick={onOpenRiotPanel}
              className="ctrl-btn min-h-[28px] px-2.5 text-[11px]"
            >
              <User size={12} aria-hidden="true" />
              <span>Cấu hình Riot ID / Key</span>
            </button>
          </div>
        </div>
      )}

      {recommendations.length > 1 && (
        <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Lọc mức ưu tiên">
          {(
            [
              ["all", `Tất cả (${recommendations.length})`],
              ["high", `Ưu tiên cao (${highCount})`],
              ["medium", "Ưu tiên vừa"],
              ["low", "Tham khảo"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              aria-pressed={filter === id}
              onClick={() => setFilter(id)}
              className={`min-h-[28px] rounded-[4px] border px-2.5 py-1 text-[11px] font-semibold transition-colors ${
                filter === id
                  ? "border-[#B82035] bg-[#B82035] text-white"
                  : "border-[#DEDADD] bg-white text-[#29262A] hover:border-[#191719]"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      )}

      <div className="grid grid-cols-1 gap-3 xl:grid-cols-2">
        {visibleRecs.map((rec) => (
          <RecommendationCard key={rec.id} recommendation={rec} />
        ))}
      </div>

      {visibleRecs.length === 0 && (
        <div className="ctrl-surface-muted p-4 text-center text-[12px] text-[#5A555C]">
          Không có khuyến nghị ở mức ưu tiên đã chọn.{" "}
          <button
            type="button"
            onClick={() => setFilter("all")}
            className="font-semibold text-[#B82035] underline"
          >
            Xem tất cả
          </button>
        </div>
      )}
    </section>
  );
}
