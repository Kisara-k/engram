// How a name answers to the words typed: in any order and form, and with a typing error or two when
// asked for. The full text is searched in the index (src-tauri/src/index.rs) by the same rules.
import { MARK_CLOSE, MARK_OPEN } from "../core/text";

interface Word {
  text: string;
  from: number;
  to: number;
}

const fold = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

const cut = (text: string): Word[] =>
  [...text.matchAll(/[\p{L}\p{N}\p{M}]+/gu)].map((m) => ({
    text: fold(m[0]),
    from: m.index,
    to: m.index + m[0].length,
  }));

/** The same names are compared at every key typed. */
const known = new Map<string, Word[]>();
const KNOWN = 20000;

function wordsOf(text: string): Word[] {
  let words = known.get(text);
  if (!words) {
    if (known.size >= KNOWN) known.clear();
    known.set(text, (words = cut(text)));
  }
  return words;
}

/** A word without its ending, so that plural, -ing and -ed forms meet. */
function stem(word: string): string {
  const cut = word.replace(/(ings?|ies|es|ed|s|y|e)$/, "");
  return (cut.length < 3 ? word : cut).replace(/([^aeiou])\1$/, "$1");
}

/** The letters a word may differ by and still be taken for the one typed. */
const tolerance = (word: string) => (word.length < 4 || /\d/.test(word) ? 0 : word.length < 6 ? 1 : 2);

/** Letters missing, added, wrong or swapped. While `open`, only the best beginning of `other` counts. */
export function typingErrors(typed: string, other: string, open: boolean): number {
  let before: number[] = [];
  let last = Array.from({ length: other.length + 1 }, (_, j) => j);
  for (let i = 1; i <= typed.length; i++) {
    const row = [i];
    for (let j = 1; j <= other.length; j++) {
      const same = typed[i - 1] === other[j - 1];
      let cost = Math.min(last[j - 1] + (same ? 0 : 1), last[j] + 1, row[j - 1] + 1);
      if (i > 1 && j > 1 && typed[i - 1] === other[j - 2] && typed[i - 2] === other[j - 1])
        cost = Math.min(cost, before[j - 2] + 1);
      row.push(cost);
    }
    [before, last] = [last, row];
  }
  return open ? Math.min(...last) : last[other.length];
}

function answers(typed: string, word: string, open: boolean, near: boolean): boolean {
  if ((open || typed.length >= 3) && word.startsWith(typed)) return true;
  if (typed === word || stem(typed) === stem(word)) return true;
  if (!near) return false;
  const allowed = tolerance(typed);
  if (allowed === 0 || word.length + allowed < typed.length) return false;
  const errors = typingErrors(typed, word, open);
  // Two errors and another first letter is mostly another word.
  return errors <= allowed && (errors < 2 || typed[0] === word[0]);
}

const mark = (text: string, ranges: [number, number][]) => {
  let out = "";
  let at = 0;
  for (const [from, to] of [...ranges].sort((a, b) => a[0] - b[0])) {
    out += text.slice(at, from) + MARK_OPEN + text.slice(from, to) + MARK_CLOSE;
    at = to;
  }
  return out + text.slice(at);
};

export interface Fit {
  /** 0 the same, 1 starts with the words, 2 holds them all, 3 holds them inside a word. */
  rank: number;
  /** The name with the matched words between search marks. */
  marked: string;
}

/** How well a name answers to the words typed; `near` allows typing errors. */
export function fit(query: string, name: string, near = false): Fit | null {
  const typed = wordsOf(query);
  const words = wordsOf(name);
  const used = new Set<Word>();
  for (const [i, one] of typed.entries()) {
    const open = i === typed.length - 1;
    const free = words.filter((w) => !used.has(w));
    const found =
      free.find((w) => w.text === one.text) ?? free.find((w) => answers(one.text, w.text, open, near));
    if (!found) break;
    used.add(found);
  }
  if (typed.length > 0 && used.size === typed.length) {
    const joined = (all: Word[]) => all.map((w) => w.text).join(" ");
    const [q, n] = [joined(typed), joined(words)];
    const rank = n === q ? 0 : n.startsWith(q) ? 1 : 2;
    return {
      rank,
      marked: mark(
        name,
        [...used].map((w) => [w.from, w.to]),
      ),
    };
  }
  const needle = query.trim().toLowerCase();
  const at = needle ? name.toLowerCase().indexOf(needle) : -1;
  return at < 0 ? null : { rank: 3, marked: mark(name, [[at, at + needle.length]]) };
}
