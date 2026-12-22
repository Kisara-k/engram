import { describe, expect, it } from "vitest";
import { type MdNode, prepareSource, splitText, transform } from "./markdownTree.ts";

const text = (value: string): MdNode => ({ type: "text", value });
const paragraph = (...children: MdNode[]): MdNode => ({
  type: "paragraph",
  children,
  position: { start: { line: 1 } },
});

describe("reading transform", () => {
  it("splits wikilinks, embeds and tags", () => {
    expect(splitText("a [[B|c]] ![[d]] #e").map((n) => n.url ?? n.data?.hProperties ?? n.value)).toEqual([
      "a ",
      "#wikilink/B%7Cc",
      " ",
      { "data-embed": "d" },
      " ",
      "#tag/e",
    ]);
  });

  it("keeps lines while removing comments and inline footnotes", () => {
    const out = prepareSource("a %%x%% b\n\n%%\ny\n%%\n\nc^[note]\n");
    expect(out.split("\n")[6]).toBe("c[^inline-1]");
    expect(out).toContain("[^inline-1]: note");
    expect(out).not.toContain("y");
  });

  it("makes callouts, highlights and block ids", () => {
    const tree: MdNode = {
      type: "root",
      children: [
        {
          type: "blockquote",
          children: [paragraph(text("[!tip]- Title\nBody"))],
          position: { start: { line: 1 } },
        },
        paragraph(text("==marked== ^id1")),
      ],
    };
    transform(tree, 4);
    const [quote, para] = tree.children!;
    expect(quote.data).toMatchObject({ hName: "details", hProperties: { "data-callout": "tip" } });
    expect(quote.children).toHaveLength(2);
    expect(para.data?.hProperties).toMatchObject({ "data-block": "id1", "data-line": 5 });
    expect(para.children![0].data?.hName).toBe("mark");
  });
});
