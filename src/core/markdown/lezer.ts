// Engram's syntax as extensions of the Lezer Markdown parser (@lezer/markdown 1.8.3). The editor
// adds `engramMarkdown` to its language; `markdownParser` parses note text outside the editor.
import {
  GFM,
  parser,
  type BlockContext,
  type BlockParser,
  type Element,
  type InlineContext,
  type InlineParser,
  type LeafBlock,
  type Line,
  type MarkdownConfig,
} from "@lezer/markdown";
import { tags } from "@lezer/highlight";
import { CALLOUT_MARKER } from "./callouts.ts";
import { mathSpanEnd } from "./math.ts";
import { tagAt } from "./tags.ts";

const HASH = 35;
const DOLLAR = 36;
const PERCENT = 37;
const EQUALS = 61;
const BANG = 33;
const OPEN = 91;
const CARET = 94;

const mark = (name: string) => ({ name, style: tags.processingInstruction });

/** `[[…]]` as `Wikilink`, `![[…]]` as `Embed`; the `WikilinkMark` children are the brackets. */
const wikilink: MarkdownConfig = {
  defineNodes: [
    { name: "Wikilink", style: tags.link },
    { name: "Embed", style: tags.link },
    mark("WikilinkMark"),
  ],
  parseInline: [
    {
      name: "Wikilink",
      before: "Link",
      parse(cx, next, pos) {
        if (next !== OPEN && next !== BANG) return -1;
        const found = /^(!?\[\[)[^[\]\n]+\]\]/.exec(cx.slice(pos, cx.end));
        if (!found) return -1;
        const end = pos + found[0].length;
        return cx.addElement(
          cx.elt(found[1].length === 3 ? "Embed" : "Wikilink", pos, end, [
            cx.elt("WikilinkMark", pos, pos + found[1].length),
            cx.elt("WikilinkMark", end - 2, end),
          ]),
        );
      },
    },
  ],
};

const hashtag: MarkdownConfig = {
  defineNodes: [{ name: "Hashtag", style: tags.link }],
  parseInline: [
    {
      name: "Hashtag",
      parse(cx, next, pos) {
        if (next !== HASH) return -1;
        const before = pos > cx.offset ? cx.slice(pos - 1, pos) : "";
        const name = tagAt(before + cx.slice(pos, cx.end), before.length);
        return name ? cx.addElement(cx.elt("Hashtag", pos, pos + name.length + 1)) : -1;
      },
    },
  ],
};

const HighlightDelimiter = { resolve: "Highlight", mark: "HighlightMark" };
const PUNCTUATION = /[\p{S}\p{P}]/u;

const highlight: MarkdownConfig = {
  defineNodes: ["Highlight", mark("HighlightMark")],
  parseInline: [
    {
      name: "Highlight",
      after: "Emphasis",
      parse(cx, next, pos) {
        if (next !== EQUALS || cx.char(pos + 1) !== EQUALS || cx.char(pos + 2) === EQUALS) return -1;
        const before = pos > cx.offset ? cx.slice(pos - 1, pos) : "";
        const after = cx.slice(pos + 2, Math.min(pos + 3, cx.end));
        const spaceBefore = /\s|^$/.test(before);
        const spaceAfter = /\s|^$/.test(after);
        const punctBefore = PUNCTUATION.test(before);
        const punctAfter = PUNCTUATION.test(after);
        return cx.addDelimiter(
          HighlightDelimiter,
          pos,
          pos + 2,
          !spaceAfter && (!punctAfter || spaceBefore || punctBefore),
          !spaceBefore && (!punctBefore || spaceAfter || punctAfter),
        );
      },
    },
  ],
};

/** An element of `length` characters between an opening and a closing mark of `marks` characters. */
function wrapped(cx: InlineContext, name: string, markName: string, from: number, to: number, marks: number) {
  return cx.addElement(
    cx.elt(name, from, to, [cx.elt(markName, from, from + marks), cx.elt(markName, to - marks, to)]),
  );
}

const inlineComment: InlineParser = {
  name: "ObsidianComment",
  before: "Emphasis",
  parse(cx, next, pos) {
    if (next !== PERCENT || cx.char(pos + 1) !== PERCENT) return -1;
    const close = cx.slice(pos + 2, cx.end).indexOf("%%");
    if (close < 0) return -1;
    return wrapped(cx, "ObsidianComment", "ObsidianCommentMark", pos, pos + 2 + close + 2, 2);
  },
};

const inlineMath: InlineParser = {
  name: "InlineMath",
  before: "Emphasis",
  parse(cx, next, pos) {
    if (next !== DOLLAR || (pos > cx.offset && cx.char(pos - 1) === DOLLAR)) return -1;
    const length = mathSpanEnd(cx.slice(pos, cx.end), 0);
    if (length === null) return -1;
    return wrapped(cx, "InlineMath", "MathMark", pos, pos + length, cx.char(pos + 1) === DOLLAR ? 2 : 1);
  },
};

/** Whether the line being read still belongs to every block the current one is inside. */
function sameContainer(cx: BlockContext, line: Line): boolean {
  // Both members are what the parser's own fenced code block reads; its types leave them out.
  return (line as unknown as { depth: number }).depth >= (cx as unknown as { stack: unknown[] }).stack.length;
}

/**
 * A block fenced by a doubled character (`%%`, `$$`). Without a closing fence it runs to the end of
 * its container, as a code fence does and as Obsidian treats an open comment.
 */
function fenced(name: string, markName: string, char: number): BlockParser {
  const fence = String.fromCharCode(char, char);
  return {
    name,
    before: "LinkReference",
    parse(cx, line) {
      if (line.next !== char || line.text.charCodeAt(line.pos + 1) !== char) return false;
      const from = cx.lineStart + line.pos;
      const children: Element[] = [cx.elt(markName, from, from + 2)];
      const close = line.text.indexOf(fence, line.pos + 2);
      if (close >= 0) {
        // Text after the closing fence makes it an inline span of an ordinary paragraph.
        if (line.text.slice(close + 2).trim() !== "") return false;
        children.push(cx.elt(markName, cx.lineStart + close, cx.lineStart + close + 2));
        const to = cx.lineStart + close + 2;
        cx.nextLine();
        cx.addElement(cx.elt(name, from, to, children));
        return true;
      }
      let to = cx.lineStart + line.text.length;
      while (cx.nextLine() && sameContainer(cx, line)) {
        children.push(...line.markers);
        to = cx.lineStart + line.text.length;
        const end = line.text.indexOf(fence, line.pos);
        if (end >= 0) {
          to = cx.lineStart + end + 2;
          children.push(cx.elt(markName, cx.lineStart + end, to));
          cx.nextLine();
          break;
        }
      }
      cx.addElement(cx.elt(name, from, to, children));
      return true;
    },
    endLeaf(_cx: BlockContext, line: Line, leaf: LeafBlock) {
      // A lone fence ends a paragraph, unless it closes a span the paragraph opened.
      return line.text.slice(line.pos).trim() === fence && leaf.content.split(fence).length % 2 === 1;
    },
  };
}

const comments: MarkdownConfig = {
  defineNodes: [
    { name: "ObsidianComment", style: tags.comment },
    { name: "ObsidianCommentBlock", block: true, style: tags.comment },
    mark("ObsidianCommentMark"),
  ],
  parseInline: [inlineComment],
  parseBlock: [fenced("ObsidianCommentBlock", "ObsidianCommentMark", PERCENT)],
};

const math: MarkdownConfig = {
  defineNodes: [
    { name: "InlineMath", style: tags.monospace },
    { name: "BlockMath", block: true, style: tags.monospace },
    mark("MathMark"),
  ],
  parseInline: [inlineMath],
  parseBlock: [fenced("BlockMath", "MathMark", DOLLAR)],
};

const DEFINITION = /^\[\^[^\]\s[]+\]:[ \t]?/;

/**
 * `[^label]` as `FootnoteRef`, `^[text]` as `InlineFootnote`, and `[^label]: text` with its indented
 * lines as `FootnoteDefinition`.
 */
const footnotes: MarkdownConfig = {
  defineNodes: [
    "FootnoteRef",
    "InlineFootnote",
    mark("FootnoteMark"),
    {
      name: "FootnoteDefinition",
      block: true,
      composite(_cx, line) {
        if (line.next < 0) return true;
        if (line.indent < line.baseIndent + 2) return false;
        line.moveBaseColumn(Math.min(line.indent, line.baseIndent + 4));
        return true;
      },
    },
  ],
  parseBlock: [
    {
      name: "FootnoteDefinition",
      before: "LinkReference",
      parse(cx, line) {
        if (line.next !== OPEN) return false;
        const found = DEFINITION.exec(line.text.slice(line.pos));
        if (!found) return false;
        const from = cx.lineStart + line.pos;
        cx.startComposite("FootnoteDefinition", line.pos);
        cx.addElement(cx.elt("FootnoteMark", from, from + found[0].trimEnd().length));
        line.moveBase(line.pos + found[0].length);
        return null;
      },
      // One definition a line, without a blank line between them.
      endLeaf: (_cx, line) => DEFINITION.test(line.text.slice(line.pos)),
    },
  ],
  parseInline: [
    {
      name: "FootnoteRef",
      before: "Link",
      parse(cx, next, pos) {
        if (next !== OPEN || cx.char(pos + 1) !== CARET) return -1;
        const found = /^\[\^[^\]\s[]+\]/.exec(cx.slice(pos, cx.end));
        if (!found) return -1;
        const to = pos + found[0].length;
        return cx.addElement(
          cx.elt("FootnoteRef", pos, to, [
            cx.elt("FootnoteMark", pos, pos + 2),
            cx.elt("FootnoteMark", to - 1, to),
          ]),
        );
      },
    },
    {
      name: "InlineFootnote",
      before: "Link",
      parse(cx, next, pos) {
        if (next !== CARET || cx.char(pos + 1) !== OPEN) return -1;
        let depth = 0;
        for (let at = pos + 1; at < cx.end; at++) {
          const char = cx.slice(at, at + 1);
          if (char === "\\") at++;
          else if (char === "[") depth++;
          else if (char === "]" && --depth === 0) {
            return cx.addElement(
              cx.elt("InlineFootnote", pos, at + 1, [
                cx.elt("FootnoteMark", pos, pos + 2),
                ...cx.parser.parseInline(cx.slice(pos + 2, at), pos + 2),
                cx.elt("FootnoteMark", at, at + 1),
              ]),
            );
          }
        }
        return -1;
      },
    },
  ],
};

/**
 * The `[!type]` at the start of a quote's first paragraph, as `CalloutMark`, so it is not taken for a
 * link. Whether the paragraph opens a quote is for the reader of the tree to check.
 */
const callouts: MarkdownConfig = {
  defineNodes: [mark("CalloutMark")],
  parseInline: [
    {
      name: "CalloutMark",
      before: "Link",
      parse(cx, next, pos) {
        if (next !== OPEN || pos !== cx.offset) return -1;
        const found = CALLOUT_MARKER.exec(cx.slice(pos, cx.end));
        return found ? cx.addElement(cx.elt("CalloutMark", pos, pos + found[0].length)) : -1;
      },
    },
  ],
};

/** Everything Obsidian adds to CommonMark and GFM. Use beside `GFM`. */
export const engramMarkdown: MarkdownConfig[] = [
  wikilink,
  hashtag,
  highlight,
  comments,
  math,
  footnotes,
  callouts,
];

/** CommonMark, GFM and Engram's syntax. Parse a note's body, not its frontmatter. */
export const markdownParser = parser.configure([GFM, engramMarkdown]);
