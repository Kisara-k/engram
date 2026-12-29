// Putting several items on a board at once: a block of cards under what the board holds.
import { api, type BulkAction } from "../../../core/api";
import { bounds, type CanvasDoc, createId, parseCanvas, serializeCanvas } from "../../canvas/model";

const SIZE = { width: 280, height: 220 };
const GAP = 40;

/** The board with a card for each file it does not show yet, and those files. */
export function withItems(doc: CanvasDoc, files: string[]): { doc: CanvasDoc; added: string[] } {
  const shown = new Set(doc.nodes.map((n) => (n.type === "file" ? n.file : undefined)));
  const added = files.filter((file) => !shown.has(file));
  if (added.length === 0) return { doc, added };
  const box = bounds(doc.nodes);
  const left = Math.round(box?.x ?? 0);
  const top = Math.round(box ? box.y + box.height + GAP : 0);
  const across = Math.ceil(Math.sqrt(added.length));
  const cards = added.map((file, i) => ({
    id: createId(),
    type: "file" as const,
    file,
    x: left + (i % across) * (SIZE.width + GAP),
    y: top + Math.floor(i / across) * (SIZE.height + GAP),
    ...SIZE,
  }));
  return { doc: { ...doc, nodes: [...doc.nodes, ...cards] }, added };
}

/** The change that puts the items on the board at `path`, or on a new one called `name`. */
export async function boardAction(
  path: string | null,
  name: string,
  files: string[],
): Promise<{ action: BulkAction; added: string[] }> {
  const item = path ? await api.itemRead(path) : null;
  const { doc, added } = withItems(parseCanvas(item?.content ?? ""), files);
  return {
    action: { do: "board", path, name, content: serializeCanvas(doc), base_hash: item?.hash ?? null },
    added,
  };
}
