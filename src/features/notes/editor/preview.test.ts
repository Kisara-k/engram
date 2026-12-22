import { ensureSyntaxTree } from "@codemirror/language";
import { EditorSelection, EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import fixture from "../../../../scripts/sample-vault/Markdown tour.md?raw";
import { blockDecorations } from "./blocks.tsx";
import { linkAt, targetResolver } from "./links.ts";
import { linkExists, previewDecorations } from "./preview.ts";
import { createEditorState, noteLanguage } from "./setup.ts";

const resolve = targetResolver(
  [{ path: "Concepts/Spaced repetition.md", name: "Spaced repetition", aliases: ["Spacing"] }],
  [{ path: "Boards/Map.canvas" }],
);

/** The state with the whole document parsed, as the editor has it once parsing has caught up. */
function parsed(state: EditorState) {
  ensureSyntaxTree(state, state.doc.length, 5000);
  return state.update({}).state;
}

function stateOf(doc: string, cursor: number | null = null) {
  return parsed(
    EditorState.create({
      doc,
      selection: EditorSelection.cursor(cursor ?? 0),
      extensions: [noteLanguage, linkExists.of(resolve)],
    }),
  );
}

/** What live preview shows: the text with hidden ranges gone and widgets as their stand-ins. */
function preview(doc: string, cursor: number | null = null) {
  const state = stateOf(doc, cursor);
  const set = previewDecorations(state, {
    reveal: cursor !== null,
    ranges: [{ from: 0, to: state.doc.length }],
  });
  const marks: { class: string; text: string }[] = [];
  const lines: { class: string; text: string }[] = [];
  let shown = "";
  let at = 0;
  for (const it = set.iter(); it.value; it.next()) {
    const spec = it.value.spec as {
      class?: string;
      widget?: { tex?: string; text?: string; done?: boolean };
    };
    if (it.from === it.to) {
      lines.push({ class: spec.class ?? "", text: state.doc.lineAt(it.from).text });
    } else if (spec.class !== undefined) {
      marks.push({ class: spec.class, text: state.sliceDoc(it.from, it.to) });
    } else {
      shown += state.sliceDoc(at, it.from);
      const widget = spec.widget;
      if (widget?.tex !== undefined) shown += `⟨${widget.tex}⟩`;
      else if (widget?.done !== undefined) shown += widget.done ? "[done]" : "[open]";
      else if (widget) shown += widget.text ?? " › ";
      at = it.to;
    }
  }
  return { shown: shown + state.sliceDoc(at), marks, lines, state };
}

const textsOf = (marks: { class: string; text: string }[], cls: string) =>
  marks.filter((m) => m.class.split(" ").includes(cls)).map((m) => m.text);

describe("live preview, cursor elsewhere", () => {
  it.each([
    ["a **b** c", "a b c", "md-strong"],
    ["a *b* c", "a b c", "md-emphasis"],
    ["a ~~b~~ c", "a b c", "md-strike"],
    ["a ==b== c", "a b c", "md-highlight"],
    ["a `b` c", "a b c", "md-code"],
    ["a %%b%% c", "a b c", "md-comment"],
    ["a [b](https://x.org) c", "a b c", "md-link"],
    ["a [[Spaced repetition]] c", "a Spaced repetition c", "md-wikilink"],
    ["a [[Spaced repetition|b]] c", "a b c", "md-wikilink"],
    ["a [[Spaced repetition#H#S]] c", "a Spaced repetition › H › S c", "md-wikilink"],
    ["a [[Spaced repetition#^id]] c", "a Spaced repetition › ^id c", "md-wikilink"],
    ["a [[#Tables]] c", "a Tables c", "md-wikilink"],
    ["a claim.[^1]", "a claim.1", "md-footnote-ref"],
    ["a ^[b] c", "a b c", "md-footnote-inline"],
    ["a $x^2$ c", "a ⟨x^2⟩ c", null],
  ])("formats %s", (source, shown, cls) => {
    const result = preview(source);
    expect(result.shown).toBe(shown);
    if (cls) expect(textsOf(result.marks, cls)).toHaveLength(1);
  });

  it("formats headings of every level and setext headings", () => {
    const result = preview("# one\n\n###### six ##\n\nset\n===\n");
    expect(result.shown).toBe("one\n\nsix\n\nset\n\n");
    expect(result.lines.map((l) => l.class).filter((c) => c.includes("md-heading"))).toEqual([
      "md-heading md-h1",
      "md-heading md-h6",
      "md-heading md-h1",
    ]);
  });

  it("shows tags as pills with their #", () => {
    const result = preview("#a and #a/b, `#no`");
    expect(result.shown).toBe("#a and #a/b, #no");
    expect(textsOf(result.marks, "md-tag")).toEqual(["#a", "#a/b"]);
  });

  it("dims a link to a note that does not exist", () => {
    const result = preview("[[Interleaving]] [[spacing]] [[#Here]] [[Map.canvas]] [[Nope.canvas]]");
    expect(textsOf(result.marks, "md-unresolved")).toEqual(["[[Interleaving]]", "[[Nope.canvas]]"]);
  });

  it("shows pictures and leaves plain brackets, code and block math as typed", () => {
    const source = "[sic] ![a](b.png) ![[c.png|10]]\n\n```\n**x** [[y]]\n```\n\n$$\nx\n$$\n";
    // Only the fences of the code block go; what is in it stays.
    expect(preview(source).shown).toBe(
      source.replace(/```/g, "").replace("![a](b.png) ![[c.png|10]]", " › " + " " + " › "),
    );
  });

  it("formats bullets, task boxes, quotes and rules", () => {
    expect(preview("- a\n- [x] b\n\n> q\n\n---\n").shown).toBe("\u2022 a\n[done] b\n\nq\n\n\n");
  });

  it("never decorates a hidden range across a line", () => {
    const result = preview("[a](\nhttps://x.org) and %%one\ntwo%%");
    expect(result.shown).toBe("a](\nhttps://x.org) and one\ntwo");
  });

  it("changes nothing in the file", () => {
    const tour = fixture.replace(/\r\n/g, "\n");
    expect(preview(tour).state.doc.toString()).toBe(tour);
  });
});

describe("live preview, cursor in an element", () => {
  const source = "a **b** [[Spaced repetition|c]] $d$";

  it.each([
    ["before the span", 2, "a **b** c ⟨d⟩"],
    ["inside the span", 4, "a **b** c ⟨d⟩"],
    ["after the span", 7, "a **b** c ⟨d⟩"],
    ["in the link", 12, "a b [[Spaced repetition|c]] ⟨d⟩"],
    ["in the math", 33, "a b c $d$"],
    ["elsewhere", 0, "a b c ⟨d⟩"],
  ])("shows the source %s", (_where, cursor, shown) => {
    expect(preview(source, cursor).shown).toBe(shown);
  });

  it("marks the revealed syntax", () => {
    expect(textsOf(preview("**b**", 3).marks, "md-syntax")).toEqual(["**", "**"]);
  });

  it("reveals every element a selection runs across", () => {
    const state = parsed(
      EditorState.create({
        doc: "**a** and *b*",
        selection: { anchor: 3, head: 12 },
        extensions: [noteLanguage],
      }),
    );
    const set = previewDecorations(state, { reveal: true, ranges: [{ from: 0, to: state.doc.length }] });
    let hidden = 0;
    for (const it = set.iter(); it.value; it.next()) if (it.value.spec.class === undefined) hidden++;
    expect(hidden).toBe(0);
  });

  it("shows a heading's marks on its line only", () => {
    expect(preview("# a\n\n## b", 1).shown).toBe("# a\n\nb");
  });
});

describe("the tour note", () => {
  const tour = fixture.replace(/\r\n/g, "\n");
  const result = preview(tour);

  it("shows the alias of the escaped link in the table", () => {
    expect(result.shown).toContain("| With a link | 30 | 74 |");
  });

  it("formats its inline elements", () => {
    expect(result.shown).toContain(
      "A paragraph with bold, italic, both, struck through, highlighted and inline code.",
    );
    expect(result.shown).toContain(
      "• To a heading below a heading: Spaced repetition › Why it works › Effort",
    );
    expect(result.shown).toContain("Inline: ⟨R = e^{-t/S}⟩ in a sentence. A price such as $5 is not math.");
    expect(textsOf(result.marks, "md-unresolved")).toContain("[[Interleaving]]");
  });
});

describe("the link under a position", () => {
  it("finds wikilinks, web addresses and Markdown notes", () => {
    const state = stateOf("[[N#H|a]] [b](https://x.org) [c](Folder/My%20note.md) d");
    expect(linkAt(state, 3)).toEqual({ note: "N#H" });
    expect(linkAt(state, 11)).toEqual({ web: "https://x.org" });
    expect(linkAt(state, 30)).toEqual({ note: "Folder/My note" });
    expect(linkAt(state, state.doc.length)).toBeNull();
  });
});

describe("blocks in live preview", () => {
  const source = "| a |\n|---|\n| 1 |\n\n> [!tip] T\n> body\n\n> plain\n\n![[pic.png]]\n\ntext";

  it("replaces tables, callouts and pictures until the selection is in one", () => {
    const state = createEditorState(source, "live");
    const at = (reveal: boolean, cursor: number) => {
      const found: [number, number][] = [];
      const moved = state.update({ selection: { anchor: cursor } }).state;
      blockDecorations(moved, reveal).between(0, source.length, (from, to) => void found.push([from, to]));
      return found.map(([from, to]) => source.slice(from, to).split("\n")[0]);
    };
    expect(at(false, 0)).toEqual(["| a |", "> [!tip] T", "![[pic.png]]"]);
    expect(at(true, 2)).toEqual(["> [!tip] T", "![[pic.png]]"]);
  });
});
