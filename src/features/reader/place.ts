// Which paragraph stands at the top of the reading column, and how far into the text that is.
// Counted in paragraphs and characters, so that the size of the window does not matter.
import type { Piece } from "./split";

/** The piece at the top of the view; null while none is drawn there. */
export function topPiece(scroller: HTMLElement): number | null {
  const top = scroller.getBoundingClientRect().top + 1;
  // By group first: asking for the place of a paragraph far away would lay it out.
  for (const group of scroller.querySelectorAll(".read-group")) {
    if (group.getBoundingClientRect().bottom <= top) continue;
    for (const piece of group.querySelectorAll<HTMLElement>("[data-at]"))
      if (piece.getBoundingClientRect().bottom > top) return Number(piece.dataset.at);
    return null;
  }
  return null;
}

/** The end of the text is on screen. */
export function atEnd(scroller: HTMLElement): boolean {
  const last = scroller.querySelector(".read-group:last-child");
  if (!last) return false;
  const { bottom, height } = scroller.getBoundingClientRect();
  return height > 0 && last.getBoundingClientRect().bottom <= bottom;
}

const sizeBefore = (pieces: Piece[], at: number) =>
  pieces.slice(0, at).reduce((sum, p) => sum + p.text.length, 0);

export const partAt = (pieces: Piece[], at: number) =>
  sizeBefore(pieces, at) / Math.max(1, sizeBefore(pieces, pieces.length));

/** The id a place is kept by: a heading has none, so the paragraph after it. */
export const blockAt = (pieces: Piece[], at: number) => pieces.slice(at).find((p) => p.block)?.block ?? null;

/** Where a kept place is: its paragraph, or what stands as far into the text when that is gone. */
export function pieceOfPlace(pieces: Piece[], place: { block: string; part: number }): number {
  const at = pieces.findIndex((p) => p.block === place.block);
  if (at >= 0) return at;
  const later = pieces.findIndex((_, i) => partAt(pieces, i) > place.part);
  return later < 0 ? 0 : Math.max(0, later - 1);
}

/** The piece a link's `^p12` or heading names. */
export function pieceOfAnchor(pieces: Piece[], anchor: string): number | null {
  const wanted = anchor.replace(/^#/, "").trim();
  if (wanted.startsWith("^")) {
    const id = wanted.slice(1).toLowerCase();
    const at = pieces.findIndex((p) => p.block?.toLowerCase() === id);
    return at < 0 ? null : at;
  }
  const words = (text: string) =>
    text
      .toLowerCase()
      .match(/[\p{L}\p{N}]+/gu)
      ?.join(" ") ?? "";
  const heading = words(wanted.split("#").pop()!);
  const at = pieces.findIndex((p) => p.level > 0 && words(p.text) === heading);
  return at < 0 ? null : at;
}
