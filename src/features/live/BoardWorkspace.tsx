import { useMemo, useState } from "react";
import { Compass, Info, Layers, Target } from "lucide-react";
import {
  BoardHexCell,
  ChampionTile,
  DataStatusBadge,
  EmptyState,
  TraitBadge,
} from "../../components/ui/ControlPrimitives";
import { UNKNOWN_DISPLAY, type NormalizedGameState } from "../../lib/dataState";
import type {
  ChampionCopySummary,
  ChampionInfo,
  CompUnit,
  HexIdentitySource,
  ItemInfo,
  OccupiedSlot,
  OverlaySnapshot,
  TargetHexMarker,
  TraitInfo,
} from "../../types";

const IDENTITY_SOURCE_LABEL: Record<HexIdentitySource, string> = {
  cursor_inspect: "Soi chuột phải",
  shop_buy_track: "Theo dõi mua Shop",
  drag_move_track: "Theo dõi kéo thả",
  trait_solver: "Giải tộc/hệ",
  visual_classifier: "Nhận diện hình ảnh",
  game_events: "Dữ liệu game (GEP)",
};

export interface BoardWorkspaceProps {
  snapshot: OverlaySnapshot;
  normalized: NormalizedGameState;
  championByApi: Map<string, ChampionInfo>;
  itemById: Map<string, ItemInfo>;
  traitByName: Map<string, TraitInfo>;
  onOpenLibrary: () => void;
}

export default function BoardWorkspace({
  snapshot,
  normalized,
  championByApi,
  itemById,
  traitByName,
  onOpenLibrary,
}: BoardWorkspaceProps) {
  const [selectedHex, setSelectedHex] = useState<number | null>(null);
  const { pinnedComp } = snapshot;
  const board = normalized.board;

  const occupiedMap = useMemo(() => new Map<number, OccupiedSlot>(board.occupiedHexes.map((s) => [s.index, s])), [board.occupiedHexes]);
  const benchMap = useMemo(() => new Map<number, OccupiedSlot>(board.benchSlots.map((s) => [s.index, s])), [board.benchSlots]);
  const markerMap = useMemo(
    () => new Map<number, TargetHexMarker>((board.positioning?.markers ?? []).map((m) => [m.boardIndex, m])),
    [board.positioning],
  );
  const coreByIndex = useMemo(() => {
    const map = new Map<number, CompUnit>();
    for (const u of pinnedComp?.coreUnits ?? []) {
      if (u.boardIndex !== null && u.boardIndex >= 0 && u.boardIndex < 28) map.set(u.boardIndex, u);
    }
    return map;
  }, [pinnedComp]);
  const misplacedSet = useMemo(() => new Set<number>(board.positioning?.misplacedIndices ?? []), [board.positioning]);
  const copyByApi = useMemo(
    () => new Map<string, ChampionCopySummary>(board.championCopies.map((c) => [c.apiName.toLowerCase(), c])),
    [board.championCopies],
  );

  const selSlot = selectedHex !== null ? occupiedMap.get(selectedHex) : undefined;
  const sel = selectedHex !== null
    ? {
        row: Math.floor(selectedHex / 7) + 1,
        col: (selectedHex % 7) + 1,
        liveStars: selSlot?.stars,
        liveUnit: selSlot?.unit ?? null,
        marker: markerMap.get(selectedHex),
        core: coreByIndex.get(selectedHex),
        misplaced: misplacedSet.has(selectedHex),
      }
    : null;

  return (
    <section aria-label="01 — Bàn cờ trực tiếp" className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="ctrl-h2 text-[15px]">01 — Bàn cờ trực tiếp</h2>
          <DataStatusBadge status={board.status} />
        </div>
        <div className="flex flex-wrap items-center gap-2 text-[12px] text-[#5A555C]">
          <span className="ctrl-num font-semibold text-[#191719]">
            BÀN CỜ:{" "}
            {!normalized.connected || board.status === "missing"
              ? UNKNOWN_DISPLAY
              : `${board.occupiedHexes.length} tướng trên sân${
                  board.benchSlots.length > 0 ? ` · ${board.benchSlots.length} hàng chờ` : ""
                }`}
          </span>
          {pinnedComp ? (
            <span className="rounded-[4px] border border-[#E6B3BC] bg-[#FBEAEC] px-2 py-0.5 text-[11px] font-semibold text-[#821629]">
              Bài ghim: {pinnedComp.title}
            </span>
          ) : (
            <button type="button" onClick={onOpenLibrary} className="ctrl-btn min-h-[28px] px-2.5 text-[11px]">
              <Target size={12} aria-hidden="true" />
              <span>Chọn bài ghim</span>
            </button>
          )}
        </div>
      </div>

      {board.positioning && (
        <div className="ctrl-surface-accent flex flex-wrap items-center justify-between gap-2 px-3 py-2">
          <div className="flex min-w-0 items-center gap-2">
            <Compass size={15} aria-hidden="true" className="shrink-0 text-[#B82035]" />
            <span className="text-[12px] font-semibold text-[#191719]">{board.positioning.summary}</span>
          </div>
          <span className="ctrl-num shrink-0 rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] px-2 py-0.5 text-[11px] font-bold text-[#191719]">
            Khớp {board.positioning.matchedCount}/{board.positioning.targetCount} ô
          </span>
        </div>
      )}

      <div className="grid grid-cols-1 gap-3 lg:grid-cols-[minmax(0,1.45fr)_minmax(240px,1fr)]">
        <div className="space-y-3">
          <div className="ctrl-surface p-3">
            <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-1.5 text-[12px] font-semibold text-[#191719]">
                <Layers size={14} aria-hidden="true" />
                <span>Sân đấu 7×4 (CV + Mục tiêu bài ghim)</span>
              </div>
              <div className="flex flex-wrap items-center gap-2 text-[11px] text-[#5A555C]">
                <span className="inline-flex items-center gap-1">
                  <span className="inline-block h-2.5 w-2.5 rounded-[2px] border border-[#191719] bg-white" />
                  Có tướng (CV)
                </span>
                <span className="inline-flex items-center gap-1">
                  <span className="inline-block h-2.5 w-2.5 rounded-[2px] border border-dashed border-[#B82035] bg-[#FBEAEC]" />
                  Ô chủ lực
                </span>
                <span className="inline-flex items-center gap-1">
                  <span className="inline-block h-2.5 w-2.5 rounded-[2px] border border-[#C23838] bg-[#FDECEC]" />
                  Đặt lệch
                </span>
              </div>
            </div>

            <div className="space-y-1.5">
              {[0, 1, 2, 3].map((row) => (
                <div key={row} className={`grid grid-cols-7 gap-1 ${row % 2 === 1 ? "pl-3 sm:pl-5" : "pr-3 sm:pr-5"}`}>
                  {[0, 1, 2, 3, 4, 5, 6].map((col) => {
                    const index = row * 7 + col;
                    const liveSlot = occupiedMap.get(index);
                    const liveStars = liveSlot?.stars;
                    const liveUnit = liveSlot?.unit ?? null;
                    const marker = markerMap.get(index);
                    const core = coreByIndex.get(index);
                    const targetApi = liveUnit?.apiName ?? marker?.apiName ?? core?.apiName;
                    const info = targetApi ? championByApi.get(targetApi.toLowerCase()) : undefined;
                    const targetItems = (core?.items ?? []).map((it) => ({
                      id: it.id,
                      name: it.name,
                      iconUrl: itemById.get(it.id)?.iconUrl,
                    }));
                    const isCarry = marker?.isCarry ?? Boolean(core && core.items.length > 0);
                    const isWrongUnit = marker?.matchStatus === "wrong_unit";

                    return (
                      <BoardHexCell
                        key={index}
                        index={index}
                        championName={liveUnit?.name ?? marker?.name ?? core?.name ?? null}
                        iconUrl={liveUnit?.iconUrl || marker?.iconUrl || info?.iconUrl}
                        cost={liveUnit?.cost ?? marker?.cost ?? core?.cost ?? info?.cost ?? null}
                        stars={liveStars ?? 0}
                        items={targetItems}
                        role={isCarry ? "C" : core && index < 14 ? "T" : null}
                        occupied={liveStars !== undefined || Boolean(marker?.occupied)}
                        isGhostTarget={Boolean(marker || core)}
                        isCarry={isCarry}
                        misplaced={misplacedSet.has(index) || isWrongUnit}
                        selected={selectedHex === index}
                        onClick={() => setSelectedHex((prev) => (prev === index ? null : index))}
                      />
                    );
                  })}
                </div>
              ))}
            </div>

            <p className="mt-2.5 flex items-start gap-1.5 text-[11px] text-[#5A555C]">
              <Info size={13} aria-hidden="true" className="mt-0.5 shrink-0" />
              <span>
                Định danh tướng từng ô tự động cập nhật khi bạn mua từ Shop, kéo thả, chuột phải soi hoặc giải ràng buộc Tộc/Hệ; ô chưa rõ tên hiển thị theo mục tiêu bài ghim.
              </span>
            </p>

            {sel && (
              <div className="mt-2.5 rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] p-2.5 text-[12px]">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="ctrl-num font-semibold text-[#191719]">Ô H{sel.row}-Ô{sel.col}</span>
                  <DataStatusBadge
                    status={
                      sel.marker?.matchStatus === "wrong_unit"
                        ? "failed"
                        : sel.liveUnit
                          ? "recognized"
                          : sel.liveStars !== undefined
                            ? (sel.marker || sel.core ? board.status : "uncertain")
                            : "missing"
                    }
                    label={
                      sel.liveUnit
                        ? `${sel.liveUnit.name} ${sel.liveStars ?? 1}★ · ${IDENTITY_SOURCE_LABEL[sel.liveUnit.source]}`
                        : sel.liveStars !== undefined
                          ? sel.marker || sel.core
                            ? `CV ${sel.liveStars}★ · Ô mục tiêu`
                            : `CV ${sel.liveStars}★ (chưa rõ tên)`
                          : sel.marker || sel.core
                            ? "Ô mục tiêu đang trống"
                            : "Ô trống"
                    }
                  />
                </div>
                {(sel.marker || sel.core) && (
                  <p className="mt-1 text-[11px] text-[#29262A]">
                    Mục tiêu bài ghim: <strong>{sel.marker?.name ?? sel.core?.name}</strong>
                    {sel.core?.items.length ? ` · Trang bị: ${sel.core.items.map((i) => i.name).join(", ")}` : ""}
                  </p>
                )}
                {sel.misplaced && (
                  <p className="mt-1 text-[11px] font-semibold text-[#8F2222]">
                    Ô này có tướng nhưng nằm ngoài các vị trí mục tiêu của bài ghim.
                  </p>
                )}
              </div>
            )}
          </div>

          <div className="ctrl-surface p-3">
            <div className="mb-2 flex items-center justify-between gap-2">
              <span className="text-[12px] font-semibold text-[#191719]">Hàng chờ (9 ô · CV cấp sao)</span>
              <DataStatusBadge
                status={board.benchSlots.length > 0 ? board.status : "missing"}
                label={board.benchSlots.length > 0 ? `${board.benchSlots.length}/9 ô có tướng` : "Chưa phát hiện"}
                compact
              />
            </div>
            <div className="grid grid-cols-9 gap-1">
              {Array.from({ length: 9 }, (_, i) => {
                const slot = benchMap.get(i);
                const stars = slot?.stars;
                const occupied = stars !== undefined;
                const unitName = slot?.unit?.name;
                return (
                  <div
                    key={i}
                    aria-label={`Hàng chờ ô ${i + 1}: ${occupied ? `${unitName ?? "tướng"} ${stars} sao` : "trống"}`}
                    className={`flex min-h-[38px] flex-col items-center justify-center rounded-[4px] border px-1 py-1 text-center ${
                      occupied ? "border-[#191719] bg-white text-[#191719]" : "border-dashed border-[#DEDADD] bg-[#EFEEEC]/70 text-[#5A555C]"
                    }`}
                  >
                    <span className="ctrl-num max-w-full truncate text-[10px] font-medium text-[#5A555C]">
                      {unitName ?? `#${i + 1}`}
                    </span>
                    <span className="ctrl-num text-[11px] font-bold">{occupied ? `${stars}★` : UNKNOWN_DISPLAY}</span>
                  </div>
                );
              })}
            </div>
          </div>
        </div>

        <div className="space-y-3">
          <div className="ctrl-surface p-3">
            <div className="mb-2 flex items-center justify-between gap-2">
              <h3 className="text-[13px] font-semibold text-[#191719]">Tộc / Hệ đang kích hoạt</h3>
              <DataStatusBadge status={board.observedTraits.length > 0 ? board.status : "missing"} compact />
            </div>
            {board.observedTraits.length > 0 ? (
              <div className="flex flex-wrap gap-1.5">
                {board.observedTraits.map((tr) => (
                  <TraitBadge
                    key={tr.id}
                    name={tr.name}
                    iconUrl={tr.iconUrl || traitByName.get(tr.name)?.iconUrl}
                    count={tr.count}
                    breakpoints={tr.breakpoints}
                    activeTierIndex={tr.activeTierIndex}
                    status={tr.status}
                  />
                ))}
              </div>
            ) : (
              <EmptyState compact status="missing" title="Chưa đọc được Tộc / Hệ" description="OCR tự động đọc cột Tộc/Hệ bên trái khi trận Đấu Trường Chân Lý đang chạy." />
            )}
          </div>

          {normalized.augmentHistory.length > 0 && (
            <div className="ctrl-surface p-3">
              <h3 className="mb-2 text-[13px] font-semibold text-[#191719]">Lõi đã chọn ({normalized.augmentHistory.length})</h3>
              <ul className="flex flex-wrap gap-1.5">
                {normalized.augmentHistory.map((name) => <li key={name} className="rounded-[4px] border border-[#DEDADD] bg-white px-2 py-0.5 text-[12px] font-medium text-[#191719]">{name}</li>)}
              </ul>
            </div>
          )}

          <div className="ctrl-surface p-3">
            <div className="mb-2 flex items-center justify-between gap-2">
              <h3 className="text-[13px] font-semibold text-[#191719]">Tướng đang soi</h3>
              <DataStatusBadge
                status={board.inspectedUnit ? board.status : "missing"}
                label={board.inspectedUnit ? `Soi: ${board.inspectedUnit.name}` : "Chưa soi"}
                compact
              />
            </div>
            {board.inspectedUnit ? (() => {
              const info = championByApi.get(board.inspectedUnit.apiName.toLowerCase());
              return (
                <div className="space-y-1.5">
                  <ChampionTile
                    name={board.inspectedUnit.name}
                    iconUrl={board.inspectedUnit.iconUrl || info?.iconUrl}
                    cost={board.inspectedUnit.cost}
                    subtitle={info?.traits.join(" · ") || "Đã đọc từ bảng thông tin tướng"}
                    selected
                  />
                  {info?.unlockHint && (
                    <p className="rounded-[4px] bg-[#F5F3F0] px-2 py-1 text-[11px] text-[#29262A]">
                      Mở khóa: {info.unlockHint}
                    </p>
                  )}
                </div>
              );
            })() : (
              <p className="text-[12px] text-[#5A555C]">Chuột phải vào tướng trong trận để OCR ghi nhận danh tính.</p>
            )}
          </div>

          <div className="ctrl-surface p-3">
            <div className="mb-2 flex items-center justify-between gap-2">
              <h3 className="text-[13px] font-semibold text-[#191719]">Tướng đã xác nhận ({board.knownUnits.length})</h3>
              <DataStatusBadge status={board.knownUnits.length > 0 ? board.status : "missing"} compact />
            </div>
            {board.knownUnits.length > 0 ? (
              <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2 lg:grid-cols-1">
                {board.knownUnits.map((unit) => {
                  const info = championByApi.get(unit.apiName.toLowerCase());
                  const copy = copyByApi.get(unit.apiName.toLowerCase());
                  const copyLabel = copy ? `${copy.copies} bản${copy.toNextStar > 0 ? ` (thiếu ${copy.toNextStar})` : ""}` : "";
                  const sub = [info?.traits.join(" · "), copyLabel].filter(Boolean).join(" · ");
                  return (
                    <ChampionTile
                      key={unit.apiName}
                      name={unit.name}
                      iconUrl={unit.iconUrl || info?.iconUrl}
                      cost={unit.cost}
                      subtitle={sub || undefined}
                    />
                  );
                })}
              </div>
            ) : (
              <p className="text-[12px] text-[#5A555C]">
                Chưa xác nhận tên tướng cụ thể trên sân (cập nhật khi soi tướng hoặc kích tộc đặc thù).
              </p>
            )}
          </div>

          {pinnedComp && pinnedComp.tips.length > 0 && (
            <div className="ctrl-surface p-3">
              <h3 className="text-[13px] font-semibold text-[#191719]">Lưu ý vận hành · {pinnedComp.title}</h3>
              <ul className="mt-2 space-y-1.5 text-[12px] text-[#29262A]">
                {pinnedComp.tips.slice(0, 3).map((tip, idx) => (
                  <li key={`${tip.stage}-${idx}`} className="rounded-[4px] bg-[#F5F3F0] px-2 py-1.5">
                    <span className="mr-1.5 font-semibold text-[#B82035]">{tip.stage}:</span>
                    <span>{tip.tip}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
