// Putting a page on a board: a note card at the nearest free place of the board's middle.
import { api } from "../../../core/api";
import { useStore } from "../../../core/store";
import { type CanvasDoc, createId, freeSpot, GRID, parseCanvas, serializeCanvas } from "../../canvas/model";

const SIZE = { width: 280, height: 220 };

/** The board with a card for `file` added; the same document when it shows it already. */
export function withNote(doc: CanvasDoc, file: string): CanvasDoc {
  if (doc.nodes.some((n) => n.type === "file" && n.file === file)) return doc;
  const xs = doc.nodes.map((n) => n.x + n.width / 2);
  const ys = doc.nodes.map((n) => n.y + n.height / 2);
  const middle = (values: number[]) =>
    values.length === 0 ? 0 : (Math.min(...values) + Math.max(...values)) / 2;
  const toGrid = (value: number) => Math.round(value / GRID) * GRID;
  const spot = freeSpot(
    doc.nodes,
    { x: toGrid(middle(xs) - SIZE.width / 2), y: toGrid(middle(ys) - SIZE.height / 2), ...SIZE },
    GRID,
  );
  const card = { id: createId(), type: "file" as const, file, ...spot, x: toGrid(spot.x), y: toGrid(spot.y) };
  return { ...doc, nodes: [...doc.nodes, card] };
}

/** Adds the card to the board at `board`. False when the board showed it already. */
export async function putOn(board: string, file: string): Promise<boolean> {
  await useStore.getState().flushAll();
  const item = await api.itemRead(board);
  const doc = parseCanvas(item.content);
  const next = withNote(doc, file);
  if (next === doc) return false;
  await api.itemSave(board, serializeCanvas(next), item.hash, "Put on board");
  return true;
}

export async function putOnNew(name: string, file: string): Promise<string> {
  await useStore.getState().flushAll();
  return api.itemCreate("Boards", name, "canvas", serializeCanvas(withNote(parseCanvas(""), file)));
}
