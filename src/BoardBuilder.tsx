import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeftRight, KeyRound, Save, Search, Trash2, X } from "lucide-react";
import AssetIcon, { costTileClass } from "./components/ui/AssetIcon";
import {
  BoardHexCell, ChampionTile, DataStatusBadge, EmptyState, ErrorState,
} from "./components/ui/ControlPrimitives";
import type { CatalogSummary } from "./types";

type BoardPiece = { champion: string; stars: number; items: string[] };
type SavedBoard = { id: string; title: string; cells: (BoardPiece | null)[] };
const BOARD_SIZE = 28;
const normalizeText = (v: string) => v.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d").trim();
const emptyBoard = (): SavedBoard => ({ id: "", title: "", cells: Array(BOARD_SIZE).fill(null) });

export function loadBoards(key: string): SavedBoard[] {
  const stored: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
  const validCell = (c: BoardPiece | null) =>
    c === null || (c && typeof c.champion === "string" && [1, 2, 3].includes(c.stars) && Array.isArray(c.items) && c.items.length === 3 && c.items.every((id) => typeof id === "string"));
  if (!Array.isArray(stored) || !stored.every((b) => b && typeof b.id === "string" && typeof b.title === "string" && Array.isArray(b.cells) && b.cells.length === BOARD_SIZE && b.cells.every(validCell))) {
    throw new Error("Dữ liệu bàn đã lưu không hợp lệ");
  }
  return stored;
}

export interface BoardBuilderProps {
  catalog: CatalogSummary;
  costClass?: (cost: number) => string;
}

export default function BoardBuilder({ catalog, costClass: _costClass = costTileClass }: BoardBuilderProps) {
  const storageKey = `tft-overlay-boards-v1-set-${catalog.setNumber}`;
  const [library, setLibrary] = useState(() => {
    try {
      return { boards: loadBoards(storageKey), error: "" };
    } catch {
      return { boards: [], error: "Không đọc được bàn đã lưu. Dữ liệu cũ được giữ lại." };
    }
  });
  const [board, setBoard] = useState<SavedBoard>(emptyBoard);
  const [slot, setSlot] = useState(0);
  const [moving, setMoving] = useState(false);
  const [champQuery, setChampQuery] = useState("");
  const [costFilter, setCostFilter] = useState<number | "ALL">("ALL");
  const [pendingSwitchId, setPendingSwitchId] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [feedback, setFeedback] = useState<{ tone: "info" | "error"; text: string } | null>(null);

  const savedBoard = library.boards.find((saved) => saved.id === board.id);
  const hasChanges = savedBoard
    ? JSON.stringify(savedBoard) !== JSON.stringify(board)
    : Boolean(board.title.trim() || board.cells.some((cell) => cell !== null));

  const champions = useMemo(() => new Map(catalog.champions.map((c) => [c.id, c])), [catalog.champions]);
  const items = useMemo(() => [...catalog.items, ...catalog.componentItems], [catalog.items, catalog.componentItems]);
  const itemMap = useMemo(() => new Map(items.map((i) => [i.id, i])), [items]);

  const filteredChampions = useMemo(() => {
    const q = normalizeText(champQuery);
    return catalog.champions
      .filter((ch) => (costFilter === "ALL" || ch.cost === costFilter) && (!q || normalizeText(ch.name).includes(q) || ch.traits.some((t) => normalizeText(t).includes(q))))
      .sort((a, b) => a.cost - b.cost || a.name.localeCompare(b.name, "vi"));
  }, [catalog.champions, champQuery, costFilter]);

  const piece = board.cells[slot];
  const selectedChampion = piece ? champions.get(piece.champion) : undefined;
  const occupied = board.cells.filter((cell): cell is BoardPiece => cell !== null);
  const slotRow = Math.floor(slot / 7) + 1;
  const slotCol = (slot % 7) + 1;

  function setPiece(next: BoardPiece | null) {
    setBoard((cur) => ({ ...cur, cells: cur.cells.map((cell, idx) => (idx === slot ? next : cell)) }));
  }

  function applyBoardSwitch(targetId: string) {
    setBoard(library.boards.find((e) => e.id === targetId) ?? emptyBoard());
    setSlot(0); setMoving(false); setPendingSwitchId(null); setConfirmDelete(false); setFeedback(null);
  }
  function requestBoardSwitch(targetId: string) {
    if (targetId === board.id) return;
    if (hasChanges) { setPendingSwitchId(targetId); setConfirmDelete(false); return; }
    applyBoardSwitch(targetId);
  }
  function selectCell(index: number) {
    if (moving && index !== slot) {
      setBoard((cur) => { const cells = [...cur.cells]; [cells[slot], cells[index]] = [cells[index], cells[slot]]; return { ...cur, cells }; });
    }
    setMoving(false); setSlot(index);
  }
  function save() {
    const title = board.title.trim();
    if (!title || !occupied.length || library.error) return;
    try {
      const next = { ...board, title, id: board.id || crypto.randomUUID() };
      const boards = [...loadBoards(storageKey).filter((s) => s.id !== next.id), next];
      localStorage.setItem(storageKey, JSON.stringify(boards));
      setLibrary({ boards, error: "" }); setBoard(next); setPendingSwitchId(null); setConfirmDelete(false);
      setFeedback({ tone: "info", text: "Đã lưu bàn cờ trên máy." });
    } catch {
      setFeedback({ tone: "error", text: "Không lưu được bàn cờ. Bản đang chỉnh vẫn còn mở." });
    }
  }
  function deleteCurrentBoard() {
    if (!board.id || library.error) return;
    try {
      const boards = loadBoards(storageKey).filter((s) => s.id !== board.id);
      localStorage.setItem(storageKey, JSON.stringify(boards));
      setLibrary({ boards, error: "" }); setBoard(emptyBoard()); setSlot(0); setMoving(false); setConfirmDelete(false); setPendingSwitchId(null);
      setFeedback({ tone: "info", text: "Đã xóa bàn cờ đã lưu." });
    } catch {
      setFeedback({ tone: "error", text: "Không xóa được bàn cờ khỏi bộ nhớ cục bộ." });
    }
  }
  async function copyCode() {
    try {
      const code = await invoke<string>("custom_team_code", { setNumber: catalog.setNumber, units: occupied.map((c) => c.champion) });
      await navigator.clipboard.writeText(code);
      setFeedback({ tone: "info", text: "Đã sao chép mã danh sách tướng." });
    } catch (err) {
      setFeedback({ tone: "error", text: `Không sao chép được mã: ${String(err)}` });
    }
  }

  return (
    <section className="space-y-3" aria-label="Dựng bàn cờ">
      <div className="ctrl-surface space-y-2.5 p-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="ctrl-card-title">Trình dựng bàn cờ 7x4</h2>
            <DataStatusBadge status="manual" label="Tự thiết kế" />
            {hasChanges && (
              <span className="rounded-[4px] border border-[#E4CFAB] bg-[#FAF3E6] px-1.5 py-0.5 text-[11px] font-semibold text-[#7D5415]">
                Chưa lưu
              </span>
            )}
          </div>
          <span className="ctrl-num text-[12px] font-semibold text-[#5A555C]">
            {occupied.length} tướng trên sân · Mùa {catalog.setNumber}
          </span>
        </div>

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-[1fr_auto]">
          <select id="board-saved-select" name="savedBoardId" aria-label="Bàn đã lưu" value={board.id} className="ctrl-input w-full" onChange={(e) => requestBoardSwitch(e.target.value)}>
            <option value="">Bàn mới</option>
            {library.boards.map((saved) => <option key={saved.id} value={saved.id}>{saved.title}</option>)}
          </select>
          <div className="flex flex-wrap items-center gap-1.5">
            <button type="button" className="ctrl-btn" disabled={!occupied.length} onClick={copyCode}>
              <KeyRound size={13} aria-hidden="true" />
              <span>Team Code</span>
            </button>
            {savedBoard && !confirmDelete && (
              <button
                type="button"
                aria-label={`Xóa bàn cờ ${savedBoard.title}`}
                onClick={() => { setConfirmDelete(true); setPendingSwitchId(null); }}
                className="ctrl-btn"
              >
                <Trash2 size={13} aria-hidden="true" />
                <span>Xóa</span>
              </button>
            )}
          </div>

          <input
            id="board-title-input"
            name="boardTitle"
            aria-label="Tên bàn cờ"
            placeholder="Nhập tên bàn cờ để lưu..."
            maxLength={80}
            className="ctrl-input w-full"
            value={board.title}
            onChange={(e) => setBoard((cur) => ({ ...cur, title: e.target.value }))}
          />
          <button type="button" className="ctrl-btn ctrl-btn-primary" disabled={!board.title.trim() || !occupied.length || Boolean(library.error)} onClick={save}>
            <Save size={13} aria-hidden="true" />
            <span>Lưu bàn</span>
          </button>
        </div>

        {pendingSwitchId !== null && (
          <div role="alert" className="flex flex-wrap items-center justify-between gap-2 rounded-[4px] border border-[#E4CFAB] border-l-[3px] border-l-[#B27B28] bg-[#FAF3E6] px-2.5 py-2 text-[12px] text-[#7D5415]">
            <span>Bàn hiện tại có thay đổi chưa lưu. Bỏ thay đổi để chuyển bàn?</span>
            <div className="flex items-center gap-1.5">
              <button type="button" onClick={() => applyBoardSwitch(pendingSwitchId)} className="ctrl-btn ctrl-btn-primary">Bỏ thay đổi</button>
              <button type="button" onClick={() => setPendingSwitchId(null)} className="ctrl-btn">Giữ lại</button>
            </div>
          </div>
        )}

        {confirmDelete && savedBoard && (
          <div role="alert" className="flex flex-wrap items-center justify-between gap-2 rounded-[4px] border border-[#EAB9B9] border-l-[3px] border-l-[#C23838] bg-[#FDECEC] px-2.5 py-2 text-[12px] text-[#8F2222]">
            <span>Xóa vĩnh viễn bàn cờ <strong>{savedBoard.title}</strong> khỏi máy?</span>
            <div className="flex items-center gap-1.5">
              <button type="button" onClick={deleteCurrentBoard} className="ctrl-btn ctrl-btn-primary">Xác nhận xóa</button>
              <button type="button" onClick={() => setConfirmDelete(false)} className="ctrl-btn">Hủy</button>
            </div>
          </div>
        )}

        {library.error && <ErrorState title="Lỗi dữ liệu lưu trữ cục bộ" message={library.error} />}
        {feedback &&
          (feedback.tone === "error"
            ? <ErrorState title="Thao tác chưa hoàn tất" message={feedback.text} />
            : <p role="status" className="rounded-[4px] border border-[#BFD8C8] bg-[#EDF5F0] px-2.5 py-1.5 text-[12px] font-medium text-[#2C563D]">{feedback.text}</p>)}
      </div>

      <div className="ctrl-surface p-3">
        <div className="mb-2 flex flex-wrap items-center justify-between gap-2 text-[11px] text-[#5A555C]">
          <span className="font-semibold uppercase tracking-[0.03em] text-[#29262A]">Bàn cờ 7x4 (Hàng 1–2: Tuyến đầu)</span>
          <span className="ctrl-num font-semibold text-[#191719]">Đang chọn: Hàng {slotRow}, Ô {slotCol}</span>
        </div>
        <div className="space-y-1">
          {[0, 1, 2, 3].map((row) => (
            <div key={row} className={`grid grid-cols-7 gap-1 ${row % 2 ? "pl-3" : "pr-3"}`}>
              {board.cells.slice(row * 7, row * 7 + 7).map((cell, col) => {
                const index = row * 7 + col;
                const champion = cell ? champions.get(cell.champion) : undefined;
                const cellItems = cell
                  ? cell.items.filter(Boolean).map((id) => ({ id, name: itemMap.get(id)?.name ?? id, iconUrl: itemMap.get(id)?.iconUrl }))
                  : [];
                return (
                  <BoardHexCell
                    key={index}
                    index={index}
                    championName={champion?.name ?? cell?.champion ?? null}
                    iconUrl={champion?.iconUrl}
                    cost={champion?.cost ?? null}
                    stars={cell?.stars ?? 0}
                    items={cellItems}
                    occupied={Boolean(cell)}
                    isCarry={cellItems.length > 0}
                    selected={index === slot}
                    onClick={() => selectCell(index)}
                  />
                );
              })}
            </div>
          ))}
        </div>
        {moving && (
          <p role="status" className="mt-2 rounded-[4px] border border-[#C1D3E3] bg-[#EDF3F8] px-2.5 py-1.5 text-[12px] font-medium text-[#32506D]">
            Chọn ô đích trên bàn cờ để chuyển hoặc đổi chỗ với Hàng {slotRow}, Ô {slotCol}.
          </p>
        )}
      </div>

      <div className="grid grid-cols-1 gap-3 lg:grid-cols-[minmax(0,0.95fr)_minmax(0,1.25fr)]">
        <div className="ctrl-surface space-y-2.5 p-3">
          <div className="flex items-center justify-between gap-2">
            <h3 className="ctrl-card-title">Chi tiết ô H{slotRow}-{slotCol}</h3>
            <div className="flex items-center gap-1.5">
              <button type="button" className={`ctrl-btn ${moving ? "ctrl-btn-dark" : ""}`} aria-pressed={moving} disabled={!piece} onClick={() => setMoving(!moving)}>
                <ArrowLeftRight size={12} aria-hidden="true" />
                <span>{moving ? "Hủy chuyển" : "Chuyển ô"}</span>
              </button>
              {piece && (
                <button type="button" className="ctrl-btn" onClick={() => { setMoving(false); setPiece(null); }}>
                  <X size={12} aria-hidden="true" />
                  <span>Bỏ tướng</span>
                </button>
              )}
            </div>
          </div>

          {piece ? (
            <div className="space-y-2.5">
              <ChampionTile
                name={selectedChampion?.name ?? piece.champion}
                iconUrl={selectedChampion?.iconUrl}
                cost={selectedChampion?.cost}
                stars={piece.stars}
                subtitle={selectedChampion ? selectedChampion.traits.join(" / ") : "Thiếu trong danh mục hiện tại"}
                selected
              />
              <div>
                <div className="mb-1 text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">Cấp sao</div>
                <div className="flex gap-1.5" role="group" aria-label="Cấp sao">
                  {[1, 2, 3].map((stars) => (
                    <button
                      key={stars}
                      type="button"
                      aria-pressed={piece.stars === stars}
                      onClick={() => setPiece({ ...piece, stars })}
                      className={`ctrl-num min-h-[30px] flex-1 rounded-[4px] border text-[12px] font-bold transition-colors ${
                        piece.stars === stars ? "border-[#B82035] bg-[#B82035] text-white" : "border-[#DEDADD] bg-white text-[#191719] hover:border-[#191719]"
                      }`}
                    >
                      {stars}★
                    </button>
                  ))}
                </div>
              </div>
              <div className="space-y-1.5">
                <div className="text-[11px] font-semibold uppercase tracking-[0.03em] text-[#5A555C]">Trang bị chuẩn (3 ô)</div>
                {piece.items.map((id, idx) => (
                  <div key={idx} className="flex items-center gap-2">
                    <AssetIcon src={id ? itemMap.get(id)?.iconUrl : undefined} name={id ? (itemMap.get(id)?.name ?? id) : "--"} size="sm" />
                    <select
                      id={`board-item-${idx + 1}`}
                      name={`boardItem${idx + 1}`}
                      aria-label={`Trang bị ${idx + 1}`}
                      className="ctrl-input flex-1"
                      value={id}
                      onChange={(e) => setPiece({ ...piece, items: piece.items.map((it, i) => (i === idx ? e.target.value : it)) })}
                    >
                      <option value="">Trang bị {idx + 1} (trống)</option>
                      {id && !items.some((item) => item.id === id) && <option value={id}>{id} (thiếu trong danh mục)</option>}
                      {items.map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
                    </select>
                  </div>
                ))}
              </div>
            </div>
          ) : (
            <EmptyState compact status="manual" title={`Ô H${slotRow}-${slotCol} đang trống`} description="Chọn một tướng từ bảng chọn bên cạnh để đặt vào ô này." />
          )}
        </div>

        <div className="ctrl-surface space-y-2 p-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="ctrl-card-title">Chọn tướng đặt vào ô</h3>
            <span className="ctrl-num text-[11px] font-semibold text-[#5A555C]">{filteredChampions.length} tướng</span>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <label className="relative min-w-[160px] flex-1">
              <Search size={13} aria-hidden="true" className="pointer-events-none absolute left-2.5 top-2.5 text-[#5A555C]" />
              <input
                id="board-champion-search"
                name="boardChampionQuery"
                aria-label="Tìm tướng để đặt vào bàn cờ"
                type="text"
                value={champQuery}
                onChange={(e) => setChampQuery(e.target.value)}
                placeholder="Tìm tên tướng hoặc tộc/hệ..."
                className="ctrl-input w-full pl-8 pr-8"
              />
              {champQuery && (
                <button type="button" aria-label="Xóa từ khóa tìm tướng" onClick={() => setChampQuery("")} className="absolute right-1 top-1 inline-flex h-7 w-7 items-center justify-center rounded-[4px] text-[#5A555C] hover:bg-[#EFEEEC]">
                  <X size={12} aria-hidden="true" />
                </button>
              )}
            </label>
            <div className="flex flex-wrap gap-1">
              {(["ALL", 1, 2, 3, 4, 5] as const).map((cost) => (
                <button
                  key={cost}
                  type="button"
                  aria-pressed={costFilter === cost}
                  onClick={() => setCostFilter(cost)}
                  className={`ctrl-num min-h-[28px] rounded-[4px] border px-2 py-0.5 text-[11px] font-semibold ${
                    costFilter === cost ? "border-[#191719] bg-[#191719] text-white" : "border-[#DEDADD] bg-[#EFEEEC] text-[#29262A] hover:border-[#191719]"
                  }`}
                >
                  {cost === "ALL" ? "Tất cả" : `${cost}v`}
                </button>
              ))}
            </div>
          </div>

          {filteredChampions.length === 0 ? (
            <EmptyState compact status="missing" title="Không tìm thấy tướng phù hợp." />
          ) : (
            <div className="grid max-h-[260px] grid-cols-1 gap-1.5 overflow-y-auto pr-1 sm:grid-cols-2">
              {filteredChampions.map((champion) => (
                <ChampionTile
                  key={champion.id}
                  name={champion.name}
                  iconUrl={champion.iconUrl}
                  cost={champion.cost}
                  subtitle={champion.traits.join(" / ")}
                  selected={piece?.champion === champion.id}
                  onClick={() => {
                    setMoving(false);
                    setPiece({
                      champion: champion.id,
                      stars: piece?.champion === champion.id ? piece.stars : 2,
                      items: piece?.champion === champion.id ? piece.items : ["", "", ""],
                    });
                  }}
                />
              ))}
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
