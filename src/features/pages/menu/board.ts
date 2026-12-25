// Putting a page on a board: a note card at the nearest free place of the board's middle.
import { api } from "../../../core/api";
import { useStore } from "../../../core/store";
import {
  bounds,
  type CanvasDoc,
  createId,
  parseCanvas,
  placeCard,
  serializeCanvas,
} from "../../canvas/model";

const SIZE = { width: 280, height: 220 };

/** The board with a card for `file` added; the same document when it shows it already. */
export function withNote(doc: CanvasDoc, file: string): CanvasDoc {
  if (doc.nodes.some((n) => n.type === "file" && n.file === file)) return doc;
  const box = bounds(doc.nodes) ?? { x: 0, y: 0, width: 0, height: 0 };
  const middle = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  const card = { id: createId(), type: "file" as const, file, ...placeCard(doc.nodes, SIZE, middle) };
  return { ...doc, nodes: [...doc.nodes, card] };
}

/** Adds the card to the board at `board`. False when the board showed it already. */
export async function putOn(board: string, file: string): Promise<boolean> {
  await useStore.getState().flushAll();
  const item = await api.itemRead(board);
  const doc = parseCanvas(item.content);
  const next = withNote(doc, file);
  if (next === doc) return false;
  await api.itemSave(board, serializeCanvas(next), item.hash, "Add card");
  return true;
}

export async function putOnNew(name: string, file: string): Promise<string> {
  await useStore.getState().flushAll();
  return api.itemCreate("Boards", name, "canvas", serializeCanvas(withNote(parseCanvas(""), file)));
}
