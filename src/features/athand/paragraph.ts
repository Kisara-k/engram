// The paragraph being worked on, told by the editor or found in a text being read, and handed to
// the side panel after a pause.

/** How long nothing may be typed, moved or scrolled before anything is looked up. */
export const PAUSE = 900;
const LONGEST = 2000;

export interface Paragraph {
  path: string;
  text: string;
  /** What the note links to now, saved or not. */
  linked: string[];
  /** There is a cursor a link can be put at. */
  writing: boolean;
}

export const PARAGRAPH = "engram:paragraph";
export const INSERT_LINK = "engram:insert-link";

/** Every link target of a text. */
export const linksOf = (text: string): string[] =>
  [...text.matchAll(/\[\[([^[\]|#\n]+)/g)].map((m) => m[1].trim());

/** The lines around `at` (from 0) up to a blank line or a heading; empty on one of those. */
export function paragraphOf(lines: readonly string[], at: number): string {
  const apart = (line: string | undefined) => line === undefined || !line.trim() || /^#{1,6}\s/.test(line);
  if (apart(lines[at])) return "";
  let from = at;
  let to = at;
  while (!apart(lines[from - 1])) from--;
  while (!apart(lines[to + 1])) to++;
  return lines
    .slice(from, to + 1)
    .join("\n")
    .slice(0, LONGEST);
}

/** The paragraph at the reader's eye in the text shown to be read in the main view. */
export function readParagraph(): string {
  const text = document.querySelector<HTMLElement>(".main.item .note-body .md-read");
  const view = text?.closest(".note-body")?.getBoundingClientRect();
  if (!text || !view) return "";
  const eye = view.top + view.height / 3;
  for (const el of text.querySelectorAll<HTMLElement>(":scope > [data-line], :scope li[data-line]")) {
    if (el.matches("ul, ol, h1, h2, h3, h4, h5, h6, pre")) continue;
    if (el.getBoundingClientRect().bottom >= eye) return (el.textContent ?? "").slice(0, LONGEST);
  }
  return "";
}
