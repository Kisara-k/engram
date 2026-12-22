// What reading mode adds to CommonMark and GFM, as a pure pass over the mdast tree and the source:
// comments, inline footnotes, callouts, highlights, wikilinks, embeds, tags, block ids and the file
// line of each block.
import {
  findTags,
  markdownParser,
  md,
  parseCalloutHeader,
  type CalloutType,
  commentRanges,
} from "../core/markdown";

export interface MdNode {
  type: string;
  value?: string;
  url?: string;
  children?: MdNode[];
  position?: { start: { line: number } };
  data?: { hName?: string; hProperties?: Record<string, unknown> };
}

/** Comments and inline footnotes out of the way, keeping every other line where it was. */
export function prepareSource(source: string): string {
  let out = "";
  let last = 0;
  for (const { from, to } of commentRanges(source)) {
    out += source.slice(last, from) + source.slice(from, to).replace(/[^\n]/g, "");
    last = to;
  }
  out += source.slice(last);
  const inline: { from: number; to: number }[] = [];
  markdownParser.parse(out).iterate({
    enter(node) {
      if (node.name !== "InlineFootnote") return;
      inline.push({ from: node.from, to: node.to });
      return false;
    },
  });
  if (inline.length === 0) return out;
  let text = "";
  const notes: string[] = [];
  last = 0;
  inline.forEach(({ from, to }, i) => {
    text += `${out.slice(last, from)}[^inline-${i + 1}]`;
    notes.push(`[^inline-${i + 1}]: ${out.slice(from + 2, to - 1).replace(/\n/g, " ")}`);
    last = to;
  });
  return `${text}${out.slice(last)}\n\n${notes.join("\n")}\n`;
}

const element = (
  type: string,
  hName: string,
  hProperties: Record<string, unknown>,
  children: MdNode[] = [],
) => ({
  type,
  data: { hName, hProperties },
  children,
});

const WIKI = /(!?)\[\[([^[\]\n]+?)\]\]/g;
const SKIP = new Set([
  "code",
  "inlineCode",
  "link",
  "linkReference",
  "definition",
  "html",
  "math",
  "inlineMath",
]);

/** One run of text as wikilinks, embeds, tags and plain text. */
export function splitText(value: string): MdNode[] {
  const out: MdNode[] = [];
  const plain = (text: string) => {
    let last = 0;
    for (const { from, to, tag } of findTags(text)) {
      if (from > last) out.push({ type: "text", value: text.slice(last, from) });
      out.push({
        type: "link",
        url: `#tag/${encodeURIComponent(tag)}`,
        children: [{ type: "text", value: `#${tag}` }],
      });
      last = to;
    }
    if (last < text.length) out.push({ type: "text", value: text.slice(last) });
  };
  let last = 0;
  for (const found of value.matchAll(WIKI)) {
    const at = found.index ?? 0;
    plain(value.slice(last, at));
    if (found[1]) out.push(element("embed", "span", { "data-embed": found[2] }));
    else out.push({ type: "link", url: `#wikilink/${encodeURIComponent(found[2])}`, children: [] });
    last = at + found[0].length;
  }
  plain(value.slice(last));
  return out;
}

/** `==text==` among one parent's children; the marked run may hold other inline elements. */
function highlights(children: MdNode[]): MdNode[] {
  const parts: (MdNode | "==")[] = [];
  for (const child of children) {
    if (child.type !== "text" || !child.value?.includes("==")) parts.push(child);
    else
      child.value.split("==").forEach((value, i) => {
        if (i > 0) parts.push("==");
        if (value) parts.push({ type: "text", value });
      });
  }
  const edge = (node: MdNode | "==" | undefined, at: "start" | "end") => {
    if (node === undefined || node === "==") return false;
    if (node.type !== "text") return true;
    return !/\s/.test(at === "start" ? node.value![0] : node.value!.slice(-1));
  };
  const out: MdNode[] = [];
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i];
    if (part !== "==") {
      out.push(part);
      continue;
    }
    let close = -1;
    if (edge(parts[i + 1], "start"))
      for (let j = i + 2; j < parts.length && close < 0; j++)
        if (parts[j] === "==" && edge(parts[j - 1], "end")) close = j;
    if (close < 0) out.push({ type: "text", value: "==" });
    else {
      out.push(
        element("highlight", "mark", { className: [md.highlight] }, parts.slice(i + 1, close) as MdNode[]),
      );
      i = close;
    }
  }
  return out;
}

/** Turns a quote that opens with `[!type]` into a callout; false for an ordinary quote. */
function callout(node: MdNode): boolean {
  const first = node.children?.[0];
  const lead = first?.type === "paragraph" ? first.children?.[0] : undefined;
  if (!lead || lead.type !== "text") return false;
  const newline = lead.value!.indexOf("\n");
  const header = parseCalloutHeader(newline < 0 ? lead.value! : lead.value!.slice(0, newline));
  if (!header) return false;

  const title: MdNode[] = [];
  const rest: MdNode[] = [];
  let into = title;
  first!.children!.forEach((child, i) => {
    let value = child.value;
    if (i === 0) value = value!.slice(header.markerLength).replace(/^[ \t]+/, "");
    if (into === title && child.type === "text" && value!.includes("\n")) {
      const at = value!.indexOf("\n");
      if (at > 0) title.push({ type: "text", value: value!.slice(0, at) });
      into = rest;
      if (value!.length > at + 1) rest.push({ type: "text", value: value!.slice(at + 1) });
    } else if (into === title && child.type === "break") {
      into = rest;
    } else if (child.type !== "text" || value) {
      into.push(child.type === "text" ? { type: "text", value } : child);
    }
  });
  if (title.length === 0) title.push({ type: "text", value: header.title });
  const body: MdNode[] = [
    ...(rest.length ? [{ type: "paragraph", children: rest, position: first!.position }] : []),
    ...node.children!.slice(1),
  ];
  const type: CalloutType = header.type;
  const fold = header.fold !== null;
  node.data = {
    hName: fold ? "details" : "div",
    hProperties: {
      className: [md.callout],
      "data-callout": type,
      ...(header.fold === "open" ? { open: true } : {}),
    },
  };
  node.children = [
    element("calloutTitle", fold ? "summary" : "div", { className: [md.calloutTitle] }, [
      element("calloutIcon", "span", { className: [md.calloutIcon], "data-icon": type }),
      element("calloutText", "span", {}, title),
    ]),
    ...(body.length ? [element("calloutBody", "div", { className: [md.calloutBody] }, body)] : []),
  ];
  return true;
}

const BLOCK_ID = /(?:^|[ \t]+)\^([\w-]+)[ \t]*$/;
const BLOCKS = new Set(["paragraph", "heading", "listItem", "blockquote", "code", "table", "math"]);

function annotate(node: MdNode, key: string, value: unknown) {
  node.data = { ...node.data, hProperties: { ...node.data?.hProperties, [key]: value } };
}

/** `offset` is the number of lines before the text in its file. */
export function transform(tree: MdNode, offset = 0) {
  const walk = (node: MdNode) => {
    if (BLOCKS.has(node.type) && node.position)
      annotate(node, "data-line", node.position.start.line + offset);
    if (node.type === "blockquote") callout(node);
    const children = node.children;
    if (!children || SKIP.has(node.type)) return;

    // `^id` at the end of a block names it; a line of its own names the block before it.
    for (let i = children.length - 1; i >= 0; i--) {
      const child = children[i];
      if (child.type !== "paragraph" && child.type !== "heading") continue;
      const last = child.children?.[child.children.length - 1];
      const found = last?.type === "text" ? BLOCK_ID.exec(last.value!) : null;
      if (!found) continue;
      last!.value = last!.value!.slice(0, found.index);
      const alone = child.children!.length === 1 && !last!.value;
      annotate(alone ? (children[i - 1] ?? node) : child, "data-block", found[1]);
      if (alone) children.splice(i, 1);
    }

    const next: MdNode[] = [];
    for (const child of highlights(children)) {
      if (child.type === "text") next.push(...splitText(child.value!));
      else {
        walk(child);
        next.push(child);
      }
    }
    node.children = next;

    // A paragraph holding only embeds is not text: its blocks must not sit in a <p>.
    if (
      node.type === "paragraph" &&
      next.some((c) => c.type === "embed") &&
      next.every((c) => c.type === "embed" || c.type === "break" || (c.type === "text" && !c.value!.trim()))
    ) {
      node.data = { hName: "div", hProperties: { ...node.data?.hProperties, className: [md.embed] } };
      node.children = next.filter((c) => c.type === "embed");
    }
  };
  walk(tree);
}
