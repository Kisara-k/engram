// `%%comments%%` for a renderer that must leave them out. Code is not a comment.
import { frontmatterLength } from "./frontmatter.ts";
import { markdownParser } from "./lezer.ts";

/** Where the comments of a note are, in order. */
export function commentRanges(source: string): { from: number; to: number }[] {
  const start = frontmatterLength(source);
  const out: { from: number; to: number }[] = [];
  markdownParser.parse(source.slice(start)).iterate({
    enter(node) {
      if (node.name !== "ObsidianComment" && node.name !== "ObsidianCommentBlock") return;
      out.push({ from: node.from + start, to: node.to + start });
      return false;
    },
  });
  return out;
}

export function stripComments(source: string): string {
  let out = "";
  let last = 0;
  for (const { from, to } of commentRanges(source)) {
    out += source.slice(last, from);
    last = to;
  }
  return out + source.slice(last);
}
