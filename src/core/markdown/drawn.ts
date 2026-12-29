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

/** The same of what a page without details of its own draws: no source, no concepts. */
const RELATED = new RegExp(TIE.source.replace("source|concepts|", ""), "i");

/** The words under a connection that say why it holds. */
const WHY = /^(?: {2}|\t)\s*(?![-*+] |\d+[.)] |[#>|])\S/;

const ITEM = /^[-*] \S.*$/;
const ANY = /./;

const SECTIONS: Record<string, [heading: string, line: RegExp][]> = {
  source: [["ideas", LISTED]],
  idea: [
    ["in my words", ANY],
    ["connections", TIE],
    ["action steps", ITEM],
    ["evidence", ITEM],
  ],
  concept: [
    ["ideas", LISTED],
    ["connections", RELATED],
  ],
  note: [["connections", RELATED]],
  journal: [["connections", RELATED]],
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
    // A source is named without a reason; words under it would go unseen.
    let tied = false;
    for (; end < lines.length && !/^#{1,6}\s/.test(lines[end]); end++) {
      if (!lines[end].trim()) continue;
      const why = tied && last === end - 1 && WHY.test(lines[end]);
      if (!why && !section[1].test(lines[end].trimEnd())) break;
      if (!why) tied = section[0] === "connections" && !/^[-*] source:/i.test(lines[end]);
      last = end;
    }
    if (last > at && (end === lines.length || /^#{1,6}\s/.test(lines[end]))) out.push([at + 1, last + 1]);
  }
  return out;
}
