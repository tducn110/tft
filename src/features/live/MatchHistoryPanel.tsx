import { useMemo, useState } from "react";
import { ChevronDown, ChevronUp, GitCompare, RefreshCw, Trophy, User } from "lucide-react";
import AssetIcon from "../../components/ui/AssetIcon";
import {
  ControlTable, DataStatusBadge, EmptyState, ErrorState, MetricTile, TraitBadge, type ControlTableColumn,
} from "../../components/ui/ControlPrimitives";
import { UNKNOWN_DISPLAY } from "../../lib/dataState";
import {
  computeTacticsStats, findTargetParticipant, resolveCatalogChampion, resolveCatalogItem, resolveCatalogTrait,
  type TacticsItemStat, type TacticsTraitStat, type TacticsUnitStat,
} from "../../lib/matchStats";
import type { CatalogSummary, LobbyScoutBoard, MatchHistoryPayload, MatchRecord, PlayerIdentity } from "../../types";

export interface MatchHistoryPanelProps {
  matchHistory: MatchHistoryPayload | null;
  player: PlayerIdentity;
  catalog: CatalogSummary | null;
  loading: boolean;
  errorMsg: string | null;
  onRefresh: () => void;
  onOpenRiotPanel: () => void;
  onCompareMatchBoards: (match: MatchRecord) => void;
}

type HistorySubTab = "matches" | "units" | "traits";
const SUB_TABS: { id: HistorySubTab; label: string }[] = [
  { id: "matches", label: "Trận đấu gần đây" },
  { id: "units", label: "Tướng & Trang bị" },
  { id: "traits", label: "Tộc / Hệ" },
];

export function matchRecordToLobbyBoards(match: MatchRecord, catalog?: CatalogSummary | null): LobbyScoutBoard[] {
  return match.participants.slice(0, 8).map((p, idx) => ({
    playerId: p.puuid || `match-p-${idx + 1}`,
    riotId: `#${p.placement} ${p.riotId || `Người chơi ${idx + 1}`}`,
    units: p.units.map((u) => `${resolveCatalogChampion(u.characterId, catalog)?.name ?? u.characterId} ${u.tier}★`),
    traits: p.traits
      .filter((tr) => tr.style > 0)
      .sort((a, b) => b.style - a.style || b.numUnits - a.numUnits)
      .map((tr) => `${tr.numUnits} ${resolveCatalogTrait(tr.name, catalog)?.name ?? tr.name}`),
    lastUpdatedRound: `Trận ${match.matchId.slice(-6)}`,
    note: `Hạng #${p.placement} · Cấp ${p.level} · ST ${p.totalDamageToPlayers}`,
  }));
}

const queueLabel = (queueId: number, gameType: string) =>
  queueId === 1100 ? "Xếp hạng" : queueId === 1090 ? "Thường" : queueId === 1130 ? "Xúc Xắc Siêu Tốc" : queueId === 1160 ? "Cặp Đôi Hoàn Hảo" : gameType || "TFT";

const fmtDuration = (secs: number) => `${Math.floor(secs / 60)}:${String(Math.floor(secs % 60)).padStart(2, "0")}`;

function fmtDate(ms: number): string {
  if (!ms) return UNKNOWN_DISPLAY;
  const d = new Date(ms);
  return Number.isNaN(d.getTime())
    ? UNKNOWN_DISPLAY
    : `${String(d.getDate()).padStart(2, "0")}/${String(d.getMonth() + 1).padStart(2, "0")} ${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

const placeBadgeClass = (place: number) =>
  place === 1 ? "border-[#B82035] bg-[#B82035] text-white" : place <= 4 ? "border-[#191719] bg-[#191719] text-white" : "border-[#C5BFC4] bg-[#EFEEEC] text-[#29262A]";

export default function MatchHistoryPanel({
  matchHistory, player, catalog, loading, errorMsg, onRefresh, onOpenRiotPanel, onCompareMatchBoards,
}: MatchHistoryPanelProps) {
  const [subTab, setSubTab] = useState<HistorySubTab>("matches");
  const [expandedId, setExpandedId] = useState<string | null>(null);

  const matches = matchHistory?.matches ?? [];
  const targetKey = matchHistory?.puuid || player.puuid || matchHistory?.riotId || player.riotId;
  const stats = useMemo(() => computeTacticsStats(matches, targetKey, catalog), [matches, targetKey, catalog]);
  const { summary } = stats;
  const maxHist = Math.max(1, ...summary.placementHistogram);

  const unitCols = useMemo<ControlTableColumn<TacticsUnitStat>[]>(() => [
    { key: "unit", header: "Tướng", render: (r) => <div className="flex items-center gap-2"><AssetIcon src={r.iconUrl} name={r.name} cost={r.cost} size="sm" /><span className="truncate font-semibold text-[#191719]">{r.name}</span></div> },
    { key: "games", header: "Trận", align: "center", render: (r) => r.games },
    { key: "avp", header: "AVP", align: "center", render: (r) => r.avgPlacement.toFixed(2) },
    { key: "top4", header: "Top 4", align: "right", render: (r) => `${r.top4Rate}%` },
    { key: "star3", header: "3★", align: "right", render: (r) => `${r.threeStarRate}%` },
  ], []);

  const itemCols = useMemo<ControlTableColumn<TacticsItemStat>[]>(() => [
    { key: "item", header: "Trang bị", render: (r) => <div className="flex items-center gap-2"><AssetIcon src={r.iconUrl} name={r.name} cost={3} size="sm" rounded="sm" /><span className="truncate font-semibold text-[#191719]">{r.name}</span></div> },
    { key: "games", header: "Trận", align: "center", render: (r) => r.games },
    { key: "avp", header: "AVP", align: "center", render: (r) => r.avgPlacement.toFixed(2) },
    { key: "top4", header: "Top 4", align: "right", render: (r) => `${r.top4Rate}%` },
  ], []);

  const traitCols = useMemo<ControlTableColumn<TacticsTraitStat>[]>(() => [
    { key: "trait", header: "Tộc / Hệ", render: (r) => <div className="flex items-center gap-2"><AssetIcon src={r.iconUrl} name={r.name} size="sm" rounded="sm" /><span className="truncate font-semibold text-[#191719]">{r.name}</span></div> },
    { key: "games", header: "Trận", align: "center", render: (r) => r.games },
    { key: "avp", header: "AVP", align: "center", render: (r) => r.avgPlacement.toFixed(2) },
    { key: "top4", header: "Top 4", align: "right", render: (r) => `${r.top4Rate}%` },
  ], []);

  const panelStatus = errorMsg ? "failed" : matches.length > 0 ? "recognized" : "missing";

  return (
    <section aria-label="04 — Lịch sử đấu và Thống kê" className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="ctrl-h2 text-[15px]">04 — Lịch sử đấu (Riot API)</h2>
          <span className="rounded-[4px] border border-[#191719] bg-[#191719] px-2 py-0.5 text-[11px] font-bold text-white">
            {player.riotId} · {player.region.toUpperCase()}
          </span>
          <DataStatusBadge status={panelStatus} label={matches.length > 0 ? `${matches.length} trận đã tải` : undefined} compact />
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {!player.apiKeyConfigured && (
            <button type="button" onClick={onOpenRiotPanel} className="ctrl-btn min-h-[28px] px-2.5 text-[11px]">
              <User size={12} aria-hidden="true" />
              <span>Nhập Riot API Key</span>
            </button>
          )}
          <button type="button" disabled={loading} onClick={onRefresh} className="ctrl-btn ctrl-btn-primary min-h-[28px] px-2.5 text-[11px]">
            <RefreshCw size={12} aria-hidden="true" className={loading ? "animate-spin" : ""} />
            <span>{loading ? "Đang tải..." : "Làm mới từ Riot API"}</span>
          </button>
        </div>
      </div>

      {errorMsg && <ErrorState title="Không tải được lịch sử đấu" message={errorMsg} onRetry={onRefresh} />}
      {!errorMsg && matchHistory?.statusMessage && (
        <p className="rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] px-2.5 py-1.5 text-[12px] text-[#29262A]">
          {matchHistory.statusMessage}
        </p>
      )}

      <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-3 lg:grid-cols-6">
        <MetricTile label="Số trận" value={summary.games > 0 ? summary.games : null} status={panelStatus} />
        <MetricTile label="Hạng TB (AVP)" value={summary.avgPlacement !== null ? summary.avgPlacement.toFixed(2) : null} status={panelStatus} emphasis={summary.avgPlacement !== null && summary.avgPlacement <= 4.0 ? "accent" : "default"} />
        <MetricTile label="Top 4 %" value={summary.top4Rate !== null ? `${summary.top4Rate}%` : null} subtext={summary.games > 0 ? `${summary.top4Count}/${summary.games} trận` : undefined} status={panelStatus} />
        <MetricTile label="Top 1 %" value={summary.winRate !== null ? `${summary.winRate}%` : null} subtext={summary.games > 0 ? `${summary.winCount}/${summary.games} trận` : undefined} status={panelStatus} />
        <MetricTile label="Cấp TB" value={summary.avgLevel !== null ? summary.avgLevel.toFixed(1) : null} status={panelStatus} />
        <MetricTile label="Sát thương TB" value={summary.avgDamage !== null ? Math.round(summary.avgDamage) : null} status={panelStatus} />
      </div>

      {summary.games > 0 && (
        <div className="ctrl-surface p-3">
          <div className="mb-2 flex items-center justify-between gap-2 text-[12px]">
            <span className="flex items-center gap-1.5 font-semibold text-[#191719]">
              <Trophy size={13} aria-hidden="true" className="text-[#B82035]" />
              <span>Phân bố hạng #1 – #8</span>
            </span>
            <span className="ctrl-num text-[11px] text-[#5A555C]">
              TB thời lượng: {summary.avgLengthSecs ? fmtDuration(summary.avgLengthSecs) : UNKNOWN_DISPLAY}
            </span>
          </div>
          <div className="grid grid-cols-8 gap-1.5">
            {summary.placementHistogram.map((count, i) => {
              const place = i + 1;
              const pct = Math.round((count / maxHist) * 100);
              const barColor = place === 1 ? "bg-[#B82035]" : place <= 4 ? "bg-[#191719]" : "bg-[#8C878E]";
              return (
                <div key={place} className="flex flex-col items-center gap-1">
                  <span className="ctrl-num text-[11px] font-bold text-[#191719]">{count}</span>
                  <div className="flex h-12 w-full items-end rounded-[2px] bg-[#EFEEEC] p-0.5">
                    <div style={{ height: count > 0 ? `${Math.max(14, pct)}%` : "0%" }} className={`w-full rounded-[2px] ${barColor}`} />
                  </div>
                  <span className="ctrl-num text-[11px] font-semibold text-[#5A555C]">#{place}</span>
                </div>
              );
            })}
          </div>
        </div>
      )}

      <div role="tablist" aria-label="Phân tích lịch sử đấu" className="inline-flex flex-wrap gap-1 rounded-[4px] border border-[#DEDADD] bg-[#EFEEEC] p-0.5">
        {SUB_TABS.map((t) => {
          const active = subTab === t.id;
          return (
            <button key={t.id} type="button" role="tab" aria-selected={active} onClick={() => setSubTab(t.id)}
              className={`min-h-[28px] rounded-[4px] px-2.5 py-1 text-[12px] font-semibold transition-colors ${active ? "bg-[#B82035] text-white" : "text-[#29262A] hover:bg-white hover:text-[#191719]"}`}>
              {t.label}
            </button>
          );
        })}
      </div>

      {subTab === "matches" && (matches.length === 0 ? (
        <EmptyState
          status="missing"
          title="Chưa có dữ liệu lịch sử đấu từ Riot API"
          description="Cấu hình Riot API Key (RGAPI-...) cho tài khoản tducn#2111 rồi bấm “Làm mới từ Riot API” để tải lịch sử Set 19 và thống kê tactics.tools thật."
          action={
            <button type="button" onClick={player.apiKeyConfigured ? onRefresh : onOpenRiotPanel} className="ctrl-btn ctrl-btn-primary min-h-[28px] px-3 text-[11px]">
              {player.apiKeyConfigured ? "Tải lịch sử ngay" : "Mở cấu hình Riot API"}
            </button>
          }
        />
      ) : (
        <div className="space-y-2">
          {matches.map((match) => {
            const me = findTargetParticipant(match, targetKey) ?? match.participants[0];
            if (!me) return null;
            const isOpen = expandedId === match.matchId;
            const activeTraits = me.traits.filter((tr) => tr.style > 0).sort((a, b) => b.style - a.style || b.numUnits - a.numUnits);

            return (
              <article key={match.matchId} className="ctrl-surface overflow-hidden">
                <div className="p-2.5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-2 text-[12px]">
                      <span className={`ctrl-num rounded-[4px] border px-2 py-0.5 text-[12px] font-bold ${placeBadgeClass(me.placement)}`}>#{me.placement}</span>
                      <span className="font-semibold text-[#191719]">{queueLabel(match.queueId, match.tftGameType)}</span>
                      <span className="ctrl-num text-[11px] text-[#5A555C]">Set {match.tftSetNumber} · {fmtDuration(match.gameLengthSecs)} · Cấp {me.level} · ST {me.totalDamageToPlayers}</span>
                      <span className="ctrl-num text-[11px] text-[#5A555C]">{fmtDate(match.gameDatetime)}</span>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <button type="button" onClick={() => onCompareMatchBoards(match)} className="ctrl-btn min-h-[28px] px-2 text-[11px]">
                        <GitCompare size={12} aria-hidden="true" />
                        <span>So sánh 8 nhà</span>
                      </button>
                      <button type="button" aria-expanded={isOpen} onClick={() => setExpandedId(isOpen ? null : match.matchId)} className="ctrl-btn min-h-[28px] px-2 text-[11px]">
                        {isOpen ? <ChevronUp size={13} aria-hidden="true" /> : <ChevronDown size={13} aria-hidden="true" />}
                        <span>{isOpen ? "Thu gọn" : "8 người chơi"}</span>
                      </button>
                    </div>
                  </div>

                  {activeTraits.length > 0 && (
                    <div className="mt-2 flex flex-wrap gap-1">
                      {activeTraits.slice(0, 6).map((tr) => {
                        const info = resolveCatalogTrait(tr.name, catalog);
                        return <TraitBadge key={tr.name} name={info?.name ?? tr.name} iconUrl={info?.iconUrl} count={tr.numUnits} active activeTierIndex={Math.max(0, tr.style - 1)} />;
                      })}
                    </div>
                  )}

                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {me.units.map((u, idx) => {
                      const champ = resolveCatalogChampion(u.characterId, catalog);
                      const name = champ?.name ?? u.characterId;
                      return (
                        <div key={`${u.characterId}-${idx}`} className="inline-flex items-center gap-1 rounded-[4px] border border-[#DEDADD] bg-[#F5F3F0] px-1.5 py-1">
                          <AssetIcon src={champ?.iconUrl} name={name} cost={champ?.cost ?? u.rarity + 1} size="sm" />
                          <div className="min-w-0">
                            <div className="flex items-center gap-1 text-[11px] font-semibold text-[#191719]">
                              <span className="max-w-[78px] truncate">{name}</span>
                              <span className="ctrl-num text-[#7D5415]">{u.tier}★</span>
                            </div>
                            {u.itemNames.length > 0 && (
                              <div className="mt-0.5 flex items-center gap-0.5">
                                {u.itemNames.slice(0, 3).map((itRaw, j) => {
                                  const it = resolveCatalogItem(itRaw, catalog);
                                  return <AssetIcon key={`${itRaw}-${j}`} src={it?.iconUrl} name={it?.name ?? itRaw} size="xs" rounded="sm" />;
                                })}
                              </div>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>

                {isOpen && (
                  <div className="border-t border-[#DEDADD] bg-[#F5F3F0] p-2.5">
                    <div className="mb-1.5 text-[11px] font-bold uppercase tracking-[0.03em] text-[#5A555C]">
                      Bảng xếp hạng 8 người chơi ({match.matchId})
                    </div>
                    <div className="space-y-1.5">
                      {match.participants.map((p) => (
                        <div key={p.puuid || p.riotId} className={`flex flex-wrap items-center justify-between gap-2 rounded-[4px] border px-2 py-1.5 ${p.puuid === me.puuid ? "border-[#B82035] bg-[#FBEAEC]/40" : "border-[#DEDADD] bg-white"}`}>
                          <div className="flex min-w-0 items-center gap-2 text-[12px]">
                            <span className={`ctrl-num rounded-[2px] border px-1.5 py-0.5 text-[11px] font-bold ${placeBadgeClass(p.placement)}`}>#{p.placement}</span>
                            <span className="max-w-[140px] truncate font-semibold text-[#191719]">{p.riotId || UNKNOWN_DISPLAY}</span>
                            <span className="ctrl-num text-[11px] text-[#5A555C]">Cấp {p.level} · ST {p.totalDamageToPlayers}</span>
                          </div>
                          <div className="flex flex-wrap items-center gap-1">
                            {p.units.slice(0, 9).map((u, idx) => {
                              const champ = resolveCatalogChampion(u.characterId, catalog);
                              return (
                                <span key={`${u.characterId}-${idx}`} title={`${champ?.name ?? u.characterId} ${u.tier}★`} className="inline-flex items-center gap-0.5 rounded-[2px] border border-[#DEDADD] bg-[#F5F3F0] px-1 py-0.5">
                                  <AssetIcon src={champ?.iconUrl} name={champ?.name ?? u.characterId} cost={champ?.cost ?? u.rarity + 1} size="xs" />
                                  <span className="ctrl-num text-[11px] font-bold text-[#7D5415]">{u.tier}★</span>
                                </span>
                              );
                            })}
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </article>
            );
          })}
        </div>
      ))}

      {subTab === "units" && (
        <div className="grid grid-cols-1 gap-3 xl:grid-cols-2">
          <div className="space-y-1.5">
            <h3 className="text-[13px] font-semibold text-[#191719]">Tướng hay dùng ({stats.unitStats.length})</h3>
            <ControlTable columns={unitCols} rows={stats.unitStats} rowKey={(r) => r.characterId} caption="Thống kê tướng từ lịch sử đấu" emptyMessage="Chưa có dữ liệu tướng từ lịch sử đấu." />
          </div>
          <div className="space-y-1.5">
            <h3 className="text-[13px] font-semibold text-[#191719]">Trang bị hay dùng ({stats.itemStats.length})</h3>
            <ControlTable columns={itemCols} rows={stats.itemStats} rowKey={(r) => r.id} caption="Thống kê trang bị từ lịch sử đấu" emptyMessage="Chưa có dữ liệu trang bị từ lịch sử đấu." />
          </div>
        </div>
      )}

      {subTab === "traits" && (
        <ControlTable columns={traitCols} rows={stats.traitStats} rowKey={(r) => r.id} caption="Thống kê tộc hệ từ lịch sử đấu" emptyMessage="Chưa có dữ liệu tộc/hệ kích hoạt từ lịch sử đấu." />
      )}
    </section>
  );
}
