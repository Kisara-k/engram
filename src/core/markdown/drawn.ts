// The parts of a note its page draws itself (the list of a source's ideas, an idea's connections,
// action steps and evidence).
// The text keeps them; showing them twice would not help. A part is left out only when every line
// of it is of the form the page reads, so nothing the owner wrote goes unseen.

const LINK = String.raw`\[\[[^\]\n]+\]\]`;
const LISTED = new RegExp(`^[-*] ${LINK}$`);
const TIE = new RegExp(
  `^[-*] (?:source|concepts|supports|contradicts|example of|applies to): ${LINK}(?:, ${LINK})*(?: \\((?:[^()\\n]|\\([^()\\n]*\\))*\\))?$`,
  "i",
);

const ITEM = /^[-*] \S.*$/;

const SECTIONS: Record<string, [heading: string, line: RegExp][]> = {
  source: [["ideas", LISTED]],
  idea: [
    ["connections", TIE],
    ["action steps", ITEM],
    ["evidence", ITEM],
  ],
  concept: [["ideas", LISTED]],
  question: [["notes used", LISTED]],
};

/** Runs of lines, from 1 and inclusive, that the page of a note of this kind draws. */
export function drawnLines(text: string, kind: string): [number, number][] {
  const sections = SECTIONS[kind];
  if (!sections) return [];
  const lines = text.split(/\r?\n/);
  const out: [number, number][] = [];
  for (let at = 0; at < lines.length; at++) {
    if (kind === "source" && /^full text: \[\[[^\]\n]+\]\]$/i.test(lines[at].trim()))
      out.push([at + 1, at + 1]);
    const heading = /^#{1,6}\s+(.*?)\s*#*$/.exec(lines[at]);
    const section = sections.find(([name]) => name === heading?.[1].toLowerCase());
    if (!section) continue;
    let end = at + 1;
    let last = at;
    for (; end < lines.length && !/^#{1,6}\s/.test(lines[end]); end++) {
      if (!lines[end].trim()) continue;
      if (!section[1].test(lines[end].trimEnd())) break;
      last = end;
    }
    if (last > at && (end === lines.length || /^#{1,6}\s/.test(lines[end]))) out.push([at + 1, last + 1]);
  }
  return out;
}
