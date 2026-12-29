// Topics that look the same: the same word but for a hyphen, a plural or one letter. By code only;
// nothing is changed without the user. What they called "Not the same" is remembered by the app.
import type { TagNode } from "../../core/api";

export interface Alike {
  /** The one with fewer items, which would go into the other. */
  node: TagNode;
  into: TagNode;
}

const KEY = "engram.topics.apart";
/** Below this one letter makes another word: "cat" and "car". */
const LONG_ENOUGH = 6;

/** The word without what people write differently: hyphens and the plural. */
function plain(name: string): string {
  return name
    .split(/[-_]/)
    .map((word) => {
      if (word.length > 4 && word.endsWith("ies")) return `${word.slice(0, -3)}y`;
      if (word.length > 4 && /(?:ss|sh|ch|x|z)es$/.test(word)) return word.slice(0, -2);
      return word.length > 4 && /[^sui]s$/.test(word) ? word.slice(0, -1) : word;
    })
    .join("");
}

/** One letter more, less, other, or two changed places. */
function oneLetterApart(a: string, b: string): boolean {
  if (Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && a[i] === b[i]) i++;
  let [endA, endB] = [a.length, b.length];
  while (endA > i && endB > i && a[endA - 1] === b[endB - 1]) {
    endA--;
    endB--;
  }
  const [left, right] = [a.slice(i, endA), b.slice(i, endB)];
  if (left.length <= 1 && right.length <= 1) return true;
  return left.length === 2 && right.length === 2 && left[0] === right[1] && left[1] === right[0];
}

function lookSame(a: string, b: string): boolean {
  if (a === b) return true;
  // Years and numbered things differ by one sign and are different.
  if (/\d/.test(a) || /\d/.test(b)) return false;
  return Math.min(a.length, b.length) >= LONG_ENOUGH && a[0] === b[0] && oneLetterApart(a, b);
}

const pairKey = (a: string, b: string) => [a, b].sort().join(" ");

/** Pairs on one level of the tree; a topic stands in one pair at most. */
export function alikeTopics(tree: TagNode[], apart: ReadonlySet<string>): Alike[] {
  const found: Alike[] = [];
  const level = (nodes: TagNode[]) => {
    const words = nodes.map((node) => ({ node, word: plain(node.name) }));
    const used = new Set<TagNode>();
    for (let i = 0; i < words.length; i++) {
      if (used.has(words[i].node)) continue;
      for (let j = i + 1; j < words.length; j++) {
        const [a, b] = [words[i], words[j]];
        if (used.has(b.node) || !lookSame(a.word, b.word)) continue;
        if (apart.has(pairKey(a.node.tag, b.node.tag))) continue;
        const [into, node] = a.node.count >= b.node.count ? [a.node, b.node] : [b.node, a.node];
        found.push({ node, into });
        used.add(a.node).add(b.node);
        break;
      }
    }
    for (const node of nodes) level(node.children);
  };
  level(tree);
  return found.sort((a, b) => b.into.count - a.into.count);
}

export function loadApart(): Set<string> {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return new Set(Array.isArray(kept) ? kept.filter((k) => typeof k === "string") : []);
  } catch {
    return new Set();
  }
}

export function keepApart(apart: ReadonlySet<string>, pair: Alike): Set<string> {
  const next = new Set(apart).add(pairKey(pair.node.tag, pair.into.tag));
  try {
    localStorage.setItem(KEY, JSON.stringify([...next]));
  } catch {
    // Without storage it holds until the view is left.
  }
  return next;
}
