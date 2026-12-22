// What counts as a tag in note text. The same rule as the index (`markdown.rs`): `#` at the start of
// a line, after a space or after `(`, then letters, digits, `_`, `-`, `/`, not digits alone.

const NAME = /^[\p{Alphabetic}\p{N}_/-]+/u;

/** The tag starting at `text[at]` (which holds the `#`), without the `#`, or null. */
export function tagAt(text: string, at: number): string | null {
  if (text[at] !== "#" || (at > 0 && !/[\s(]/.test(text[at - 1]))) return null;
  const name = NAME.exec(text.slice(at + 1))?.[0];
  return name && !/^\d+$/.test(name) ? name : null;
}

/** Tags in a run of prose that holds no code. */
export function findTags(text: string): { from: number; to: number; tag: string }[] {
  const out: { from: number; to: number; tag: string }[] = [];
  for (let at = text.indexOf("#"); at >= 0; at = text.indexOf("#", at + 1)) {
    const tag = tagAt(text, at);
    if (tag) out.push({ from: at, to: at + tag.length + 1, tag });
  }
  return out;
}
