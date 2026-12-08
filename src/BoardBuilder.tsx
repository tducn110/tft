import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CatalogSummary } from "./types";

type BoardPiece = { champion: string; stars: number; items: string[] };
type SavedBoard = { id: string; title: string; cells: (BoardPiece | null)[] };
const BOARD_SIZE = 28;

export function loadBoards(key: string): SavedBoard[] {
  const stored: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
  if (!Array.isArray(stored) || !stored.every(board =>
    board && typeof board.id === "string" && typeof board.title === "string" &&
    Array.isArray(board.cells) && board.cells.length === BOARD_SIZE && board.cells.every((cell: BoardPiece | null) =>
      cell === null || (cell && typeof cell.champion === "string" && [1, 2, 3].includes(cell.stars) &&
        Array.isArray(cell.items) && cell.items.length === 3 && cell.items.every(id => typeof id === "string"))))) {
    throw new Error("Dữ liệu bàn đã lưu không hợp lệ");
  }
  return stored;
}

export default function BoardBuilder({ catalog, costClass }: { catalog: CatalogSummary; costClass: (cost: number) => string }) {
  const storageKey = `tft-overlay-boards-v1-set-${catalog.setNumber}`;
  const [library, setLibrary] = useState(() => {
    try { return { boards: loadBoards(storageKey), error: "" }; }
    catch { return { boards: [], error: "Không đọc được bàn đã lưu. Dữ liệu cũ được giữ lại." }; }
  });
  const [board, setBoard] = useState<SavedBoard>(() => ({ id: "", title: "", cells: Array(BOARD_SIZE).fill(null) }));
  const [slot, setSlot] = useState(0);
  const [moving, setMoving] = useState(false);
  const [message, setMessage] = useState("");
  const savedBoard = library.boards.find(saved => saved.id === board.id);
  const hasChanges = savedBoard ? JSON.stringify(savedBoard) !== JSON.stringify(board) :
    Boolean(board.title.trim() || board.cells.some(cell => cell !== null));
  const champions = new Map(catalog.champions.map(champion => [champion.id, champion]));
  const piece = board.cells[slot];
  const items = [...catalog.items, ...catalog.componentItems];
  const control = "min-w-0 rounded border border-slate-700 bg-slate-900 px-2 py-1.5 text-slate-100 disabled:opacity-50";
  const occupied = board.cells.filter(cell => cell !== null);

  function setPiece(next: BoardPiece | null) {
    setBoard(current => ({ ...current, cells: current.cells.map((cell, index) => index === slot ? next : cell) }));
  }

  function selectCell(index: number) {
    if (moving && index !== slot) {
      setBoard(current => {
        const cells = [...current.cells];
        [cells[slot], cells[index]] = [cells[index], cells[slot]];
        return { ...current, cells };
      });
    }
    setMoving(false);
    setSlot(index);
  }

  function save() {
    const title = board.title.trim();
    if (!title || !occupied.length || library.error) return;
    try {
      const next = { ...board, title, id: board.id || crypto.randomUUID() };
      const boards = [...loadBoards(storageKey).filter(saved => saved.id !== next.id), next];
      localStorage.setItem(storageKey, JSON.stringify(boards));
      setLibrary({ boards, error: "" });
      setBoard(next);
      setMessage("Đã lưu bàn cờ trên máy");
    } catch { setMessage("Không lưu được bàn cờ. Bản đang chỉnh vẫn còn mở."); }
  }

  async function copyCode() {
    try {
      const code = await invoke<string>("custom_team_code", { setNumber: catalog.setNumber, units: occupied.map(cell => cell.champion) });
      await navigator.clipboard.writeText(code);
      setMessage("Đã sao chép mã danh sách tướng");
    } catch (err) { setMessage(`Không sao chép được mã: ${String(err)}`); }
  }

  return (
    <section className="space-y-2" aria-label="Dựng bàn cờ">
      <div className="grid grid-cols-[1fr_auto] gap-1">
        <select aria-label="Bàn đã lưu" value={board.id} className={control} onChange={event => {
          if (hasChanges && !window.confirm("Bỏ các thay đổi chưa lưu trên bàn này?")) return;
          const saved = library.boards.find(entry => entry.id === event.target.value);
          setBoard(saved ?? { id: "", title: "", cells: Array(BOARD_SIZE).fill(null) });
          setSlot(0); setMoving(false); setMessage("");
        }}>
          <option value="">Bàn mới</option>
          {library.boards.map(saved => <option key={saved.id} value={saved.id}>{saved.title}</option>)}
        </select>
        <button type="button" className={control} disabled={!occupied.length} onClick={copyCode}>Team Code</button>
        <input aria-label="Tên bàn cờ" placeholder="Tên bàn cờ" maxLength={80} className={control}
          value={board.title} onChange={event => setBoard(current => ({ ...current, title: event.target.value }))} />
        <button type="button" className={control} disabled={!board.title.trim() || !occupied.length || Boolean(library.error)} onClick={save}>Lưu bàn</button>
      </div>
      <div className="flex justify-between gap-1 text-[10px] text-slate-300">
        <span>Tuyến đầu · {occupied.length} tướng</span>
        {hasChanges && <span>Chưa lưu</span>}
      </div>
      <div className="space-y-1">
        {[0, 1, 2, 3].map(row => <div key={row} className={`grid grid-cols-7 gap-0.5 ${row % 2 ? "pl-2.5" : "pr-2.5"}`}>
          {board.cells.slice(row * 7, row * 7 + 7).map((cell, col) => {
            const index = row * 7 + col;
            const champion = cell && champions.get(cell.champion);
            const label = champion?.name ?? cell?.champion ?? "Trống";
            return <button key={index} type="button" aria-pressed={index === slot} aria-label={`Hàng ${row + 1}, ô ${col + 1}: ${label}`}
              title={label} onClick={() => selectCell(index)}
              className={`h-7 min-w-0 truncate rounded border px-0.5 text-[10px] ${champion ? costClass(champion.cost) : "border-slate-700 text-slate-400"} ${index === slot ? "ring-1 ring-amber-300" : ""}`}>
              {cell ? label : "·"}
            </button>;
          })}
        </div>)}
      </div>
      <div className="grid grid-cols-[1fr_auto] items-center gap-1">
        <select aria-label="Tướng ở ô đang chọn" value={piece?.champion ?? ""} className={control} onChange={event => {
          setMoving(false);
          setPiece(event.target.value ? { champion: event.target.value, stars: 2, items: ["", "", ""] } : null);
        }}>
          <option value="">Chọn tướng cho ô {slot + 1}</option>
          {piece && !champions.has(piece.champion) && <option value={piece.champion}>{piece.champion} (thiếu trong danh mục)</option>}
          {catalog.champions.map(champion => <option key={champion.id} value={champion.id}>
            {champion.name} · {champion.cost}v · {champion.traits.join(" / ")}
          </option>)}
        </select>
        <button type="button" className={control} aria-pressed={moving} disabled={!piece} onClick={() => setMoving(!moving)}>
          {moving ? "Hủy chuyển" : "Chuyển ô"}
        </button>
        {piece && <>
          <select aria-label="Cấp sao" className={control} value={piece.stars} onChange={event => setPiece({ ...piece, stars: Number(event.target.value) })}>
            {[1, 2, 3].map(stars => <option key={stars} value={stars}>{stars} sao</option>)}
          </select>
          <button type="button" className={control} onClick={() => { setMoving(false); setPiece(null); }}>Bỏ tướng</button>
          {piece.items.map((id, index) => <select key={index} aria-label={`Trang bị ${index + 1}`} className={`${control} col-span-2`} value={id}
            onChange={event => setPiece({ ...piece, items: piece.items.map((item, i) => i === index ? event.target.value : item) })}>
            <option value="">Trang bị {index + 1}</option>
            {id && !items.some(item => item.id === id) && <option value={id}>{id} (thiếu trong danh mục)</option>}
            {items.map(item => <option key={item.id} value={item.id}>{item.name}</option>)}
          </select>)}
        </>}
      </div>
      {(library.error || message || moving) && <p role="status" className="text-[11px] text-slate-200">
        {library.error || (moving ? "Chọn ô đích để chuyển hoặc đổi chỗ." : message)}
      </p>}
    </section>
  );
}

