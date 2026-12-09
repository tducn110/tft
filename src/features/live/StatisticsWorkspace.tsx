import { useMemo, useState, type ComponentProps } from "react";
import { Crosshair, Edit3, GitCompare, RotateCcw, User } from "lucide-react";
import AssetIcon from "../../components/ui/AssetIcon";
import {
  ControlTable, DataStatusBadge, EmptyState, OpponentRow, type ControlTableColumn,
} from "../../components/ui/ControlPrimitives";
import {
  UNKNOWN_DISPLAY, type DataStatus, type NormalizedGameState, type OpponentScoutingEntry,
} from "../../lib/dataState";
import { summarizePinnedTraits } from "../comps/catalogSelectors";
import ItemsTab from "../items/ItemsTab";
import type {
  CatalogSummary, ChampionInfo, ItemInfo, LobbyScoutBoard, OverlaySnapshot, TraitInfo,
} from "../../types";

export type StatsSubTab = "champions" | "traits" | "items" | "opponents";

export interface StatisticsWorkspaceProps {
  snapshot: OverlaySnapshot;
  normalized: NormalizedGameState;
  catalog: CatalogSummary | null;
  subTab: StatsSubTab;
  onSubTabChange: (tab: StatsSubTab) => void;
  championByApi: Map<string, ChampionInfo>;
  itemById: Map<string, ItemInfo>;
  traitByName: Map<string, TraitInfo>;
  itemsTabProps: ComponentProps<typeof ItemsTab>;
  lobbyBoards: LobbyScoutBoard[];
  onUpdateOpponent: (id: string, patch: Partial<OpponentScoutingEntry>, base?: OpponentScoutingEntry) => void;
  onAssignInspectedToOpponent: (opp: OpponentScoutingEntry) => void;
  onStampOpponentRound: (opp: OpponentScoutingEntry) => void;
  onResetOpponents: () => void;
  onOpenRiotPanel: () => void;
  onCompareLobbyBoards: () => void;
}

interface ChampStatRow {
  apiName: string; name: string; iconUrl?: string; cost: number | null;
  sources: string[]; starsLabel: string; traits: string[]; roleLabel: string;
  items: { id: string; name: string; iconUrl?: string }[]; status: DataStatus;
}

interface TraitStatRow {
  id: string; name: string; iconUrl?: string; currentCount: number | null;
  breakpoints: number[]; nextBreakpoint: number | null; targetCount: number | null; status: DataStatus;
}

const SUB_TABS: { id: StatsSubTab; label: string }[] = [
  { id: "champions", label: "Tướng" },
  { id: "traits", label: "Tộc / Hệ" },
  { id: "items", label: "Trang bị" },
  { id: "opponents", label: "Đối thủ" },
];

export default function StatisticsWorkspace({
  snapshot, normalized, catalog, subTab, onSubTabChange,
  championByApi, itemById, traitByName, itemsTabProps, lobbyBoards,
  onUpdateOpponent, onAssignInspectedToOpponent, onStampOpponentRound,
  onResetOpponents, onOpenRiotPanel, onCompareLobbyBoards,
}: StatisticsWorkspaceProps) {
  const [editingOppId, setEditingOppId] = useState<string | null>(null);
  const [confirmResetOpps, setConfirmResetOpps] = useState(false);

  const champRows = useMemo<ChampStatRow[]>(() => {
    const map = new Map<string, ChampStatRow>();
    const upsert = (api: string, row: Omit<ChampStatRow, "sources"> & { source: string }) => {
      const key = api.toLowerCase();
      const prev = map.get(key);
      if (!prev) { map.set(key, { ...row, sources: [row.source] }); return; }
      if (!prev.sources.includes(row.source)) prev.sources.push(row.source);
      if (!prev.iconUrl && row.iconUrl) prev.iconUrl = row.iconUrl;
      if (prev.cost === null && row.cost !== null) prev.cost = row.cost;
      if (!prev.traits.length && row.traits.length) prev.traits = row.traits;
      if (!prev.items.length && row.items.length) prev.items = row.items;
      if (prev.roleLabel === UNKNOWN_DISPLAY && row.roleLabel !== UNKNOWN_DISPLAY) prev.roleLabel = row.roleLabel;
      if (prev.starsLabel === UNKNOWN_DISPLAY && row.starsLabel !== UNKNOWN_DISPLAY) prev.starsLabel = row.starsLabel;
      if (prev.status === "missing" && row.status !== "missing") prev.status = row.status;
    };

    for (const u of normalized.board.knownUnits) {
      const info = championByApi.get(u.apiName.toLowerCase());
      upsert(u.apiName, {
        apiName: u.apiName, name: u.name, iconUrl: u.iconUrl || info?.iconUrl, cost: u.cost ?? info?.cost ?? null,
        source: "Trên sân", starsLabel: UNKNOWN_DISPLAY, traits: info?.traits ?? [], roleLabel: UNKNOWN_DISPLAY, items: [],
        status: normalized.board.status,
      });
    }
    for (const s of normalized.shop.items) {
      if (!s.championName || !s.apiName) continue;
      const info = championByApi.get(s.apiName.toLowerCase());
      upsert(s.apiName, {
        apiName: s.apiName, name: s.championName, iconUrl: s.iconUrl || info?.iconUrl, cost: s.cost ?? info?.cost ?? null,
        source: s.shouldBuy ? "Cửa hàng (MUA)" : "Cửa hàng", starsLabel: UNKNOWN_DISPLAY,
        traits: s.traits.length ? s.traits : info?.traits ?? [], roleLabel: s.highlightReason || UNKNOWN_DISPLAY, items: [],
        status: s.status,
      });
    }
    for (const u of snapshot.pinnedComp?.coreUnits ?? []) {
      const info = championByApi.get(u.apiName.toLowerCase());
      upsert(u.apiName, {
        apiName: u.apiName, name: u.name, iconUrl: info?.iconUrl, cost: u.cost ?? info?.cost ?? null,
        source: "Bài ghim", starsLabel: u.stars > 0 ? `Mục tiêu ${u.stars}★` : UNKNOWN_DISPLAY,
        traits: info?.traits ?? [], roleLabel: u.items.length > 0 ? "Chủ lực" : "Khung chính",
        items: u.items.map((it) => ({ id: it.id, name: it.name, iconUrl: itemById.get(it.id)?.iconUrl })),
        status: "missing",
      });
    }
    return [...map.values()].sort((a, b) => (b.cost ?? 0) - (a.cost ?? 0) || a.name.localeCompare(b.name, "vi"));
  }, [normalized.board, normalized.shop.items, snapshot.pinnedComp, championByApi, itemById]);

  const traitRows = useMemo<TraitStatRow[]>(() => {
    const map = new Map<string, TraitStatRow>();
    for (const tr of normalized.board.observedTraits) {
      map.set(tr.name, {
        id: tr.id, name: tr.name, iconUrl: tr.iconUrl || traitByName.get(tr.name)?.iconUrl,
        currentCount: tr.count, breakpoints: tr.breakpoints, nextBreakpoint: tr.nextBreakpoint,
        targetCount: null, status: tr.status,
      });
    }
    for (const pt of summarizePinnedTraits(snapshot.pinnedComp, championByApi, traitByName)) {
      const prev = map.get(pt.name);
      const info = traitByName.get(pt.name);
      if (prev) prev.targetCount = pt.count;
      else map.set(pt.name, {
        id: info?.id ?? pt.name, name: pt.name, iconUrl: pt.iconUrl || info?.iconUrl,
        currentCount: null, breakpoints: info?.breakpoints ?? [], nextBreakpoint: info?.breakpoints[0] ?? null,
        targetCount: pt.count, status: "missing",
      });
    }
    return [...map.values()].sort(
      (a, b) => (b.currentCount ?? -1) - (a.currentCount ?? -1) || (b.targetCount ?? 0) - (a.targetCount ?? 0) || a.name.localeCompare(b.name, "vi"),
    );
  }, [normalized.board.observedTraits, snapshot.pinnedComp, championByApi, traitByName]);

  const champCols = useMemo<ControlTableColumn<ChampStatRow>[]>(() => [
    {
      key: "champ", header: "Tướng",
      render: (r) => (
        <div className="flex items-center gap-2">
          <AssetIcon src={r.iconUrl} name={r.name} cost={r.cost} size="sm" />
          <div className="min-w-0">
            <div className="truncate font-semibold text-[#191719]">{r.name}</div>
            <div className="truncate text-[11px] text-[#5A555C]">{r.sources.join(" · ")}</div>
          </div>
        </div>
      ),
    },
    { key: "cost", header: "Giá", align: "center", render: (r) => (r.cost !== null ? `${r.cost}v` : UNKNOWN_DISPLAY) },
    { key: "stars", header: "Sao / Mục tiêu", render: (r) => <span className="ctrl-num text-[11px]">{r.starsLabel}</span> },
    { key: "traits", header: "Tộc / Hệ", render: (r) => <span className="text-[11px] text-[#29262A]">{r.traits.length ? r.traits.join(" · ") : UNKNOWN_DISPLAY}</span> },
    {
      key: "role", header: "Vai trò & Trang bị",
      render: (r) => (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[11px] font-medium text-[#29262A]">{r.roleLabel}</span>
          {r.items.length > 0 && (
            <span className="inline-flex items-center gap-0.5">
              {r.items.slice(0, 3).map((it, i) => <AssetIcon key={`${it.id}-${i}`} src={it.iconUrl} name={it.name} size="xs" rounded="sm" />)}
            </span>
          )}
        </div>
      ),
    },
    { key: "status", header: "Nguồn", align: "right", render: (r) => <DataStatusBadge status={r.status} compact /> },
  ], []);

  const traitCols = useMemo<ControlTableColumn<TraitStatRow>[]>(() => [
    {
      key: "trait", header: "Tộc / Hệ",
      render: (r) => (
        <div className="flex items-center gap-2">
          <AssetIcon src={r.iconUrl} name={r.name} size="sm" rounded="sm" />
          <span className="font-semibold text-[#191719]">{r.name}</span>
        </div>
      ),
    },
    { key: "cur", header: "Hiện tại", align: "center", render: (r) => <span className="ctrl-num font-bold">{r.currentCount ?? UNKNOWN_DISPLAY}</span> },
    { key: "bp", header: "Mốc kích hoạt", align: "center", render: (r) => (r.breakpoints.length ? r.breakpoints.join("/") : UNKNOWN_DISPLAY) },
    { key: "next", header: "Mốc kế tiếp", align: "center", render: (r) => r.nextBreakpoint ?? UNKNOWN_DISPLAY },
    { key: "tgt", header: "Bài ghim", align: "center", render: (r) => r.targetCount ?? UNKNOWN_DISPLAY },
    { key: "st", header: "Trạng thái", align: "right", render: (r) => <DataStatusBadge status={r.status} compact /> },
  ], []);

  const scoutById = useMemo(() => new Map(lobbyBoards.map((b) => [b.playerId, b])), [lobbyBoards]);
  const lobbyEntries = normalized.opponents.items;
  const hasLiveLobby = normalized.lobbyPlayers.length > 0;
  const editedCount = lobbyEntries.filter((o) => !o.isSelf && (o.status === "manual" || o.contested)).length;
  const contestedCount = lobbyEntries.filter((o) => !o.isSelf && o.contested).length;
  const hasInspectSignal = Boolean(normalized.board.inspectedUnit || normalized.board.observedTraits.length > 0);
  const latestRoundStamp = lobbyBoards.map((b) => b.lastUpdatedRound).filter(Boolean)[0] ?? null;

  return (
    <section aria-label="02 — Thống kê trận đấu" className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="ctrl-h2 text-[15px]">02 — Thống kê trận đấu</h2>
          <DataStatusBadge status={normalized.globalStatus} compact />
        </div>

        <div role="tablist" aria-label="Danh mục thống kê" className="inline-flex flex-wrap gap-1 rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] p-0.5">
          {SUB_TABS.map((t) => {
            const active = subTab === t.id;
            return (
              <button key={t.id} type="button" role="tab" aria-selected={active} onClick={() => onSubTabChange(t.id)}
                className={`min-h-[28px] rounded-[4px] px-2.5 py-1 text-[12px] font-semibold transition-colors ${active ? "bg-[#B82035] text-white" : "text-[#29262A] hover:bg-white hover:text-[#191719]"}`}>
                {t.label}
                {t.id === "opponents" && contestedCount > 0 && (
                  <span className="ctrl-num ml-1 rounded-[2px] bg-white/20 px-1 text-[11px]">{contestedCount}</span>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {subTab === "champions" && (
        <div className="space-y-2">
          <p className="text-[12px] text-[#5A555C]">Tổng hợp tướng đã xác nhận trên sân, trong Cửa hàng hiện tại và khung bài ghim — không bịa DPS hay tỷ lệ thắng.</p>
          <ControlTable columns={champCols} rows={champRows} rowKey={(r) => r.apiName} caption="Bảng thống kê tướng" emptyMessage="Chưa có tướng nào từ Cửa hàng, Bàn cờ hoặc bài đang ghim." />
        </div>
      )}

      {subTab === "traits" && (
        <div className="space-y-2">
          <p className="text-[12px] text-[#5A555C]">Đối chiếu Tộc / Hệ OCR đọc được với mốc danh mục và bài ghim. Khi OCR thiếu số lượng, trạng thái sẽ báo Chưa chắc chắn.</p>
          <ControlTable columns={traitCols} rows={traitRows} rowKey={(r) => `${r.id}-${r.name}`} caption="Bảng thống kê Tộc / Hệ" emptyMessage="Chưa có dữ liệu Tộc / Hệ từ OCR hoặc bài đang ghim." />
        </div>
      )}

      {subTab === "items" && (
        <div className="space-y-2.5">
          <div className="ctrl-surface flex flex-wrap items-center justify-between gap-2 px-3 py-2">
            <div className="flex flex-wrap items-center gap-2">
              <DataStatusBadge
                status={normalized.board.observedItems.length > 0 || normalized.board.itemBenchCount > 0 ? normalized.board.status : "manual"}
                label={
                  normalized.board.itemBenchCount > 0
                    ? `Overlay CV: ${normalized.board.itemBenchCount}/10 ô khay đồ`
                    : "Nhập thủ công"
                }
              />
              <span className="text-[12px] text-[#29262A]">
                {normalized.board.observedItems.length > 0
                  ? `OCR vừa soi thấy: ${normalized.board.observedItems.map((i) => i.name).join(", ")}.`
                  : "Overlay đếm số mảnh trên khay bên trái và đọc tên đồ khi bạn soi tướng; nhập thêm mảnh bên dưới để tra công thức ghép."}
              </span>
            </div>
            {normalized.board.observedItems.length > 0 && (
              <div className="flex flex-wrap items-center gap-1">
                {normalized.board.observedItems.slice(0, 6).map((it) => (
                  <span key={it.id} className="inline-flex items-center gap-1 rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] px-1.5 py-0.5 text-[11px] font-medium text-[#191719]">
                    <AssetIcon src={it.iconUrl || itemById.get(it.id)?.iconUrl} name={it.name} size="xs" rounded="sm" />
                    <span>{it.name}</span>
                  </span>
                ))}
              </div>
            )}
          </div>
          {catalog ? <ItemsTab {...itemsTabProps} /> : <EmptyState title="Đang tải danh mục trang bị..." status="missing" compact />}
        </div>
      )}

      {subTab === "opponents" && (
        <div className="space-y-2.5">
          <div className="ctrl-surface-muted flex flex-wrap items-start justify-between gap-2 p-3">
            <div className="min-w-0 flex-1 space-y-1">
              <div className="flex flex-wrap items-center gap-2">
                <DataStatusBadge status={hasLiveLobby ? "recognized" : "missing"} label={hasLiveLobby ? `Sảnh trực tiếp (${lobbyEntries.length})` : "Chưa có danh sách sảnh"} />
                <DataStatusBadge status="manual" label={`Ghi chú ${editedCount} nhà`} />
                {latestRoundStamp && <span className="ctrl-num text-[11px] font-semibold text-[#191719]">Cập nhật gần nhất: Vòng {latestRoundStamp}</span>}
              </div>
              <p className="text-[12px] text-[#29262A]">
                {hasLiveLobby ? normalized.opponents.detail : (
                  <>Chưa nhận danh sách sảnh trực tiếp cho <strong>{normalized.player.riotId}</strong>. Vào trận TFT để nhận tự động qua Live Client API, hoặc đồng bộ Riot Games API.</>
                )}
              </p>
            </div>
            <div className="flex shrink-0 flex-wrap items-center gap-1.5">
              <button type="button" onClick={onCompareLobbyBoards} className="ctrl-btn ctrl-btn-dark min-h-[28px] px-2.5 text-[11px]">
                <GitCompare size={12} aria-hidden="true" />
                <span>So sánh 8 nhà</span>
              </button>
              {!hasLiveLobby && (
                <button type="button" onClick={onOpenRiotPanel} className="ctrl-btn min-h-[28px] px-2.5 text-[11px]">
                  <User size={12} aria-hidden="true" />
                  <span>Cấu hình Riot API</span>
                </button>
              )}
              {editedCount > 0 && (confirmResetOpps ? (
                <div className="flex items-center gap-1.5">
                  <button type="button" onClick={() => { setConfirmResetOpps(false); setEditingOppId(null); onResetOpponents(); }} className="ctrl-btn ctrl-btn-primary min-h-[28px] px-2.5 text-[11px]">Xác nhận xóa</button>
                  <button type="button" onClick={() => setConfirmResetOpps(false)} className="ctrl-btn min-h-[28px] px-2.5 text-[11px]">Hủy</button>
                </div>
              ) : (
                <button type="button" onClick={() => setConfirmResetOpps(true)} className="ctrl-btn min-h-[28px] px-2.5 text-[11px]">
                  <RotateCcw size={12} aria-hidden="true" />
                  <span>Xóa ghi chú</span>
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            {lobbyEntries.map((opp, idx) => {
              const isEditing = editingOppId === opp.id;
              const scout = scoutById.get(opp.id);
              const metaParts = [
                opp.lobbySource ? (opp.isSelf ? "Bạn" : opp.isDead ? "Bị loại" : "Đang sống") : null,
                opp.lobbySource
                  ? opp.lobbySource === "live_api"
                    ? "Live API"
                    : opp.lobbySource === "ocr_sidebar"
                      ? "Overlay OCR"
                      : "Riot API"
                  : null,
                scout?.lastUpdatedRound ? `Vòng ${scout.lastUpdatedRound}` : null,
                scout?.units.length ? `${scout.units.length} tướng soi` : null,
                opp.note || null,
              ].filter(Boolean);

              return (
                <div key={opp.id} className="space-y-1">
                  <div className="flex flex-wrap items-stretch gap-1.5">
                    <OpponentRow
                      slotLabel={opp.isSelf ? "BẠN" : `#${idx + 1}`}
                      name={opp.name} hp={opp.hp} level={opp.level} traits={opp.traits} contested={opp.contested}
                      note={metaParts.join(" · ") || undefined} status={opp.status}
                      onToggleContest={opp.isSelf ? undefined : () => onUpdateOpponent(opp.id, { contested: !opp.contested, status: "manual" }, opp)}
                      className={`min-w-0 flex-1 ${opp.isSelf ? "border-[#191719] bg-[#F5F3F0]" : opp.isDead ? "opacity-65" : ""}`}
                    />
                    {!opp.isSelf && hasInspectSignal && (
                      <button
                        type="button"
                        onClick={() => onAssignInspectedToOpponent(opp)}
                        title="Gán tướng/tộc đang soi vào nhà này"
                        className="ctrl-btn shrink-0 px-2 text-[11px]"
                      >
                        <Crosshair size={12} aria-hidden="true" />
                        <span className="hidden md:inline">Gán đang soi</span>
                      </button>
                    )}
                    {!opp.isSelf && (
                      <button type="button" aria-expanded={isEditing} aria-label={`Chỉnh sửa ghi chú ${opp.name}`} onClick={() => setEditingOppId(isEditing ? null : opp.id)}
                        className={`ctrl-btn shrink-0 px-2.5 text-[11px] ${isEditing ? "ctrl-btn-dark" : ""}`}>
                        <Edit3 size={12} aria-hidden="true" />
                        <span className="hidden sm:inline">{isEditing ? "Đóng" : "Sửa"}</span>
                      </button>
                    )}
                  </div>

                  {!opp.isSelf && isEditing && (
                    <div className="grid grid-cols-1 gap-2 rounded-[4px] border border-[#191719] bg-[#F5F3F0] p-2.5 sm:grid-cols-4">
                      <label htmlFor={`${opp.id}-name`} className="flex flex-col gap-1 text-[11px] font-medium text-[#29262A]">
                        <span>Tên đối thủ</span>
                        <input id={`${opp.id}-name`} name={`${opp.id}-name`} autoComplete="off" type="text" value={opp.name} disabled={Boolean(opp.lobbySource)} onChange={(e) => onUpdateOpponent(opp.id, { name: e.target.value, status: "manual" }, opp)} className="ctrl-input min-h-[28px] text-[12px] disabled:opacity-70" />
                      </label>
                      <label htmlFor={`${opp.id}-level`} className="flex flex-col gap-1 text-[11px] font-medium text-[#29262A]">
                        <span>Cấp (1–10)</span>
                        <input id={`${opp.id}-level`} name={`${opp.id}-level`} autoComplete="off" type="number" min={1} max={10} placeholder={UNKNOWN_DISPLAY} value={opp.level ?? ""} onChange={(e) => { const v = e.target.value.trim(); onUpdateOpponent(opp.id, { level: v === "" ? null : Math.max(1, Math.min(10, Number(v))), status: "manual" }, opp); }} className="ctrl-input ctrl-num min-h-[28px] text-[12px]" />
                      </label>
                      <label htmlFor={`${opp.id}-hp`} className="flex flex-col gap-1 text-[11px] font-medium text-[#29262A]">
                        <span>Máu (0–100)</span>
                        <input id={`${opp.id}-hp`} name={`${opp.id}-hp`} autoComplete="off" type="number" min={0} max={100} placeholder={UNKNOWN_DISPLAY} value={opp.hp ?? ""} onChange={(e) => { const v = e.target.value.trim(); onUpdateOpponent(opp.id, { hp: v === "" ? null : Math.max(0, Math.min(100, Number(v))), status: "manual" }, opp); }} className="ctrl-input ctrl-num min-h-[28px] text-[12px]" />
                      </label>
                      <label htmlFor={`${opp.id}-traits`} className="flex flex-col gap-1 text-[11px] font-medium text-[#29262A]">
                        <span>Tộc / Hệ (dấu phẩy)</span>
                        <input id={`${opp.id}-traits`} name={`${opp.id}-traits`} autoComplete="off" type="text" placeholder="VD: K/DA, Thuật Sư" value={opp.traits.join(", ")} onChange={(e) => onUpdateOpponent(opp.id, { traits: e.target.value.split(",").map((s) => s.trim()).filter(Boolean), status: "manual" }, opp)} className="ctrl-input min-h-[28px] text-[12px]" />
                      </label>
                      <div className="flex flex-wrap items-end gap-2 sm:col-span-4">
                        <label htmlFor={`${opp.id}-note`} className="flex min-w-0 flex-1 flex-col gap-1 text-[11px] font-medium text-[#29262A]">
                          <span>Ghi chú vị trí / chủ lực</span>
                          <input id={`${opp.id}-note`} name={`${opp.id}-note`} autoComplete="off" type="text" placeholder="VD: Đặt Ahri góc phải, cầm Bùa Xanh" value={opp.note ?? ""} onChange={(e) => onUpdateOpponent(opp.id, { note: e.target.value, status: "manual" }, opp)} className="ctrl-input min-h-[28px] text-[12px]" />
                        </label>
                        <button type="button" onClick={() => onStampOpponentRound(opp)} className="ctrl-btn min-h-[30px] shrink-0 px-2.5 text-[11px]">
                          Cập nhật vòng này
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      )}
    </section>
  );
}
