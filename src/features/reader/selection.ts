// What is selected in the reading column, by paragraph and in the words as they are shown. Letters
// and digits are counted as the core counts them (marks.rs), so that it finds the same place.
import type { Selected } from "../../core/api";

export const letters = (text: string) => text.match(/[\p{Alphabetic}\p{N}]/gu)?.length ?? 0;

const textBefore = (box: Element, node: Node, offset: number) => {
  const range = document.createRange();
  range.selectNodeContents(box);
  range.setEnd(node, offset);
  return range.toString();
};

/** The part of a range inside each paragraph of `root` that has an id. */
export function selectedIn(root: Element, range: Range): Selected[] {
  const out: Selected[] = [];
  for (const box of root.querySelectorAll<HTMLElement>("[data-block] > .read-text")) {
    if (!range.intersectsNode(box)) continue;
    const part = document.createRange();
    part.selectNodeContents(box);
    if (range.compareBoundaryPoints(Range.START_TO_START, part) > 0)
      part.setStart(range.startContainer, range.startOffset);
    if (range.compareBoundaryPoints(Range.END_TO_END, part) < 0)
      part.setEnd(range.endContainer, range.endOffset);
    const quote = part.toString().trim();
    if (letters(quote) === 0) continue;
    out.push({
      block: box.parentElement!.dataset.block!,
      quote,
      near: letters(textBefore(box, part.startContainer, part.startOffset)),
    });
  }
  return out;
}

/** The highlight an element of the text stands in, as a selection of all of it. */
export function highlightAt(target: Element): { mark: HTMLElement; selected: Selected } | null {
  const mark = target.closest<HTMLElement>("mark");
  const box = mark?.closest<HTMLElement>(".read-text");
  const block = box?.parentElement?.dataset.block;
  if (!mark || !box || !block) return null;
  const quote = mark.textContent!.trim();
  return { mark, selected: { block, quote, near: letters(textBefore(box, mark, 0)) } };
}

export const quoteOf = (selected: Selected[]) => selected.map((s) => s.quote.replace(/\s+/g, " ")).join(" ");
