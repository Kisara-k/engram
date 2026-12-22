// The parts of `[[target#heading#sub|alias]]`, `[[target#^block|alias]]` and `[[#heading]]`.
import { parseImageSize, type ImageSize } from "./size.ts";

export interface Span {
  from: number;
  to: number;
}

export interface Wikilink {
  /** Empty for a link to a place in the note itself. */
  target: string;
  /** Heading path, outermost first; empty without a heading. */
  headings: string[];
  /** Block id without its `^`. */
  block: string | null;
  alias: string | null;
  /** The separator before the alias, within the inner text. Covers the backslash of `\|`. */
  pipe: Span | null;
  /** `|200` or `|200x120`, meaningful on an image embed. */
  size: ImageSize | null;
}

/** `inner` is the text between `[[` and `]]`. In a table the pipe is written `\|`. */
export function parseWikilink(inner: string): Wikilink {
  const separator = /\\?\|/.exec(inner);
  const pipe = separator ? { from: separator.index, to: separator.index + separator[0].length } : null;
  const place = pipe ? inner.slice(0, pipe.from) : inner;
  const alias = pipe ? inner.slice(pipe.to).trim() || null : null;
  const [target, ...anchors] = place.split("#").map((part) => part.trim());
  const block = anchors[0]?.startsWith("^") ? anchors[0].slice(1) || null : null;
  return {
    target,
    headings: block ? [] : anchors.filter(Boolean),
    block,
    alias,
    pipe,
    size: alias === null ? null : parseImageSize(alias),
  };
}

/** The place inside the target, as written after the first `#`. */
export function wikilinkAnchor(link: Wikilink): string | null {
  if (link.block !== null) return `^${link.block}`;
  return link.headings.length > 0 ? link.headings.join("#") : null;
}

export const ANCHOR_SEPARATOR = " › ";

/** The text a link shows when its syntax is hidden. */
export function wikilinkLabel(link: Wikilink): string {
  if (link.alias !== null) return link.alias;
  const block = link.block === null ? [] : [`^${link.block}`];
  return [link.target, ...link.headings, ...block].filter(Boolean).join(ANCHOR_SEPARATOR);
}
