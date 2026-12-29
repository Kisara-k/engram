// The part of an idea that its owner wrote in their own words: found, changed and taken out of the
// note's text. Pure.
import { parseFrontmatter } from "../../core/text";

export const OWN_WORDS = "In my words";

/** The headings of a text outside its frontmatter and code, by line from 0. */
function headings(lines: string[], first: number): { at: number; level: number; text: string }[] {
  const out = [];
  let fence = false;
  for (let at = first; at < lines.length; at++) {
    if (/^\s*(```|~~~)/.test(lines[at])) fence = !fence;
    const found = fence ? null : /^(#{1,6})\s+(.*?)\s*#*$/.exec(lines[at]);
    if (found) out.push({ at, level: found[1].length, text: found[2].toLowerCase() });
  }
  return out;
}

function parts(content: string) {
  const lines = content.split(/\r?\n/);
  const all = headings(lines, parseFrontmatter(content).lines);
  const at = all.findIndex((h) => h.text === OWN_WORDS.toLowerCase());
  return {
    lines,
    all,
    from: at < 0 ? -1 : all[at].at,
    to: at < 0 ? -1 : (all[at + 1]?.at ?? lines.length),
  };
}

/** What stands under the heading; null when there is no such part. */
export function ownWords(content: string): string | null {
  const { lines, from, to } = parts(content);
  return from < 0
    ? null
    : lines
        .slice(from + 1, to)
        .join("\n")
        .trim();
}

/** The note with these words there: before its other sections when the part is new, without the part
 * when they are empty. */
export function withOwnWords(content: string, words: string): string {
  const { lines, all, from, to } = parts(content);
  // A line that would start a section of its own stays a line of this one.
  const text = words.trim().replace(/^(#{1,6}\s)/gm, "\\$1");
  const block = text ? [`## ${OWN_WORDS}`, "", ...text.split(/\r?\n/), ""] : [];
  if (from >= 0) lines.splice(from, to - from, ...block);
  else if (text) {
    const next = all.find((h) => h.level > 1)?.at;
    if (next !== undefined) lines.splice(next, 0, ...block);
    else {
      while (lines.length > 0 && !lines[lines.length - 1].trim()) lines.pop();
      lines.push("", ...block);
    }
  }
  // The line end that the last part had.
  if (lines[lines.length - 1] !== "") lines.push("");
  return lines.join(content.includes("\r\n") ? "\r\n" : "\n");
}
