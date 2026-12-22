// Live preview, inline: decorations over the Lezer Markdown tree that format each element in place and
// hide its syntax unless the selection touches it. The text itself is never changed.
import { syntaxTree } from "@codemirror/language";
import { type EditorState, Facet, type Range, StateEffect, StateField } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";
import {
  ANCHOR_SEPARATOR,
  headingClass,
  type HeadingLevel,
  isImageTarget,
  md,
  parseWikilink,
  splitImageAlt,
} from "../../../core/markdown";
import { external } from "./document.ts";
import type { SyntaxNode } from "./links.ts";
import { MathWidget } from "./mathWidget.ts";
import { notePath, PictureWidget } from "./pictureWidget.tsx";

/** Whether a link target names something in the vault. */
export const linkExists = Facet.define<(target: string) => boolean, (target: string) => boolean>({
  combine: (values) => values[0] ?? (() => true),
});

/** The compact input formats inline only: a pasted heading stays at the size of the text around it. */
export const inlineOnly = Facet.define<boolean, boolean>({ combine: (values) => values.includes(true) });

/** The list bullet, the divider line. */
class MarkWidget extends WidgetType {
  constructor(
    readonly className: string,
    readonly text: string,
  ) {
    super();
  }
  eq(other: MarkWidget) {
    return other.className === this.className;
  }
  toDOM() {
    const element = document.createElement("span");
    element.className = this.className;
    element.textContent = this.text;
    return element;
  }
  ignoreEvent() {
    return false;
  }
}

/** A task's box: a click writes `x` or a space between the brackets. */
class TaskWidget extends WidgetType {
  constructor(readonly done: boolean) {
    super();
  }
  eq(other: TaskWidget) {
    return other.done === this.done;
  }
  toDOM(view: EditorView) {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.className = md.task;
    box.checked = this.done;
    box.setAttribute("aria-label", this.done ? "Done task" : "Open task");
    box.addEventListener("mousedown", (e) => e.preventDefault());
    box.addEventListener("click", (e) => {
      e.preventDefault();
      const from = view.posAtDOM(box) + 1;
      const now = view.state.sliceDoc(from, from + 1);
      view.dispatch({ changes: { from, to: from + 1, insert: now === " " ? "x" : " " }, userEvent: "input" });
    });
    return box;
  }
  ignoreEvent() {
    return true;
  }
}

class SeparatorWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const element = document.createElement("span");
    element.textContent = ANCHOR_SEPARATOR;
    return element;
  }
  ignoreEvent() {
    return false;
  }
}

const hidden = Decoration.replace({});
const separator = Decoration.replace({ widget: new SeparatorWidget() });
const syntaxMark = Decoration.mark({ class: md.syntax });
const bullet = Decoration.replace({ widget: new MarkWidget("md-bullet", "\u2022") });
const divider = Decoration.replace({ widget: new MarkWidget(md.rule, "") });

const STYLED: Record<string, { class: string; marks: string }> = {
  Emphasis: { class: md.emphasis, marks: "EmphasisMark" },
  StrongEmphasis: { class: md.strong, marks: "EmphasisMark" },
  Strikethrough: { class: md.strike, marks: "StrikethroughMark" },
  Highlight: { class: md.highlight, marks: "HighlightMark" },
  InlineCode: { class: md.code, marks: "CodeMark" },
  ObsidianComment: { class: md.comment, marks: "ObsidianCommentMark" },
  ObsidianCommentBlock: { class: md.comment, marks: "ObsidianCommentMark" },
  FootnoteRef: { class: md.footnoteRef, marks: "FootnoteMark" },
  InlineFootnote: { class: md.footnoteInline, marks: "FootnoteMark" },
};

export interface PreviewOptions {
  /** False before the editor was first used: everything is shown formatted. */
  reveal: boolean;
  ranges: readonly { from: number; to: number }[];
}

const HANDLED = new Set([
  "Link",
  "Autolink",
  "URL",
  "Image",
  "Wikilink",
  "Embed",
  "Hashtag",
  "InlineMath",
  "ListMark",
  "TaskMarker",
  "Blockquote",
  "QuoteMark",
  "FencedCode",
  "HorizontalRule",
  "FootnoteDefinition",
]);

export function previewDecorations(state: EditorState, options: PreviewOptions): DecorationSet {
  const exists = state.facet(linkExists);
  const out: Range<Decoration>[] = [];
  const seen = new Set<string>();
  const text = (from: number, to: number) => state.sliceDoc(from, to);
  const touches = (from: number, to: number) =>
    options.reveal && state.selection.ranges.some((r) => r.from <= to && r.to >= from);
  const oneLine = (from: number, to: number) => state.doc.lineAt(from).to >= to;
  const mark = (from: number, to: number, cls: string, attributes?: Record<string, string>) => {
    if (to > from) out.push(Decoration.mark({ class: cls, attributes }).range(from, to));
  };
  /** A piece of syntax: hidden, or shown faint while its element is being edited. */
  const syntax = (from: number, to: number, shown: boolean, as: Decoration = hidden) => {
    if (to <= from) return;
    if (shown) out.push(syntaxMark.range(from, to));
    else if (oneLine(from, to)) out.push(as.range(from, to));
  };
  const lineClass = (at: number, cls: string) =>
    out.push(Decoration.line({ class: cls }).range(state.doc.lineAt(at).from));

  const heading = (node: SyntaxNode, level: HeadingLevel, setext: boolean) => {
    const shown = touches(node.from, node.to);
    const marks = node.getChildren("HeaderMark");
    if (setext) {
      const underline = marks[marks.length - 1];
      for (let at = node.from; at < underline.from; at = state.doc.lineAt(at).to + 1)
        lineClass(at, headingClass(level));
      syntax(underline.from, underline.to, shown);
      return;
    }
    lineClass(node.from, headingClass(level));
    marks.forEach((m, index) => {
      let { from, to } = m;
      // The spaces between a mark and the title belong to the mark.
      if (index === 0) while (to < node.to && /[ \t]/.test(text(to, to + 1))) to++;
      else while (from > node.from && /[ \t]/.test(text(from - 1, from))) from--;
      syntax(from, to, shown);
    });
  };

  const link = (node: SyntaxNode) => {
    const marks = node.getChildren("LinkMark");
    const url = node.getChild("URL");
    // Without an address, brackets are only brackets.
    if (!url || marks.length < 2) return;
    const shown = touches(node.from, node.to);
    mark(marks[0].to, marks[1].from, md.link, { "data-href": text(url.from, url.to) });
    syntax(node.from, marks[0].to, shown);
    syntax(marks[1].from, node.to, shown);
  };

  const wikilink = (node: SyntaxNode) => {
    const from = node.from + 2;
    const to = node.to - 2;
    const parts = parseWikilink(text(from, to));
    const shown = touches(node.from, node.to);
    const missing = parts.target !== "" && !exists(parts.target);
    mark(node.from, node.to, missing ? `${md.wikilink} ${md.unresolved}` : md.wikilink);
    syntax(node.from, from, shown);
    syntax(to, node.to, shown);
    if (parts.pipe && parts.alias !== null) {
      syntax(from, from + parts.pipe.to, shown);
      return;
    }
    const end = parts.pipe ? from + parts.pipe.from : to;
    if (parts.pipe) syntax(end, to, shown);
    if (shown) return;
    // `Note#Heading` reads as `Note › Heading`; a link within the note shows the heading alone.
    const place = text(from, end);
    for (let at = place.indexOf("#"); at >= 0; at = place.indexOf("#", at + 1))
      out.push((at === 0 ? hidden : separator).range(from + at, from + at + 1));
  };

  const picture = (node: SyntaxNode, src: string, alt: string, size: PictureWidget["size"]) => {
    const widget = new PictureWidget(src, state.facet(notePath), alt, size);
    out.push(Decoration.replace({ widget }).range(node.from, node.to));
  };

  const inlineMath = (node: SyntaxNode) => {
    const [open, close] = node.getChildren("MathMark");
    if (touches(node.from, node.to) || !oneLine(node.from, node.to)) {
      mark(node.from, node.to, md.math);
      return;
    }
    const widget = new MathWidget(text(open.to, close.from), open.to - open.from === 2);
    out.push(Decoration.replace({ widget }).range(node.from, node.to));
  };

  const lines = (from: number, to: number, cls: string) => {
    for (let at = state.doc.lineAt(from).from; at <= to; at = state.doc.lineAt(at).to + 1) {
      lineClass(at, cls);
      if (state.doc.lineAt(at).to >= state.doc.length) break;
    }
  };
  /** Whether the selection is on the line of `at`: a line's own mark shows then. */
  const onLine = (at: number) => {
    const line = state.doc.lineAt(at);
    return touches(line.from, line.to);
  };

  const inCode = (at: number) => {
    for (let node: SyntaxNode | null = syntaxTree(state).resolveInner(at, 1); node; node = node.parent)
      if (node.name === "FencedCode" || node.name === "CodeBlock") return true;
    return false;
  };

  /** What a line is by itself: the space between blocks, or one ending in a block's id. */
  const plainLines = () => {
    for (const range of options.ranges)
      for (let at = range.from; at <= range.to; at = state.doc.lineAt(at).to + 1) {
        const line = state.doc.lineAt(at);
        if (!seen.has(`line:${line.from}`) && !inCode(line.from)) {
          seen.add(`line:${line.from}`);
          if (!line.text.trim()) {
            const above = line.number > 1 ? state.doc.line(line.number - 1).text : "";
            lineClass(line.from, /^#{1,6}\s/.test(above) ? "md-blank md-after-heading" : "md-blank");
          }
          const id = /(?:^|[ \t])(\^[\w-]+)[ \t]*$/.exec(line.text);
          if (id) {
            const from = line.from + line.text.lastIndexOf(id[1]);
            mark(from, from + id[1].length, "md-blockid");
          }
        }
        if (line.to >= state.doc.length) break;
      }
  };

  /** A bullet becomes a dot, or nothing before a task box. */
  const listMark = (node: SyntaxNode) => {
    const item = node.parent;
    lineClass(node.from, "md-item");
    const task = item?.getChild("Task");
    if (touches(node.from, node.to)) return;
    if (task) {
      let to = node.to;
      while (to < state.doc.length && text(to, to + 1) === " ") to++;
      syntax(node.from, to, false);
    } else if (item?.parent?.name === "BulletList") out.push(bullet.range(node.from, node.to));
    else mark(node.from, node.to, md.list);
  };

  if (!state.facet(inlineOnly)) plainLines();

  for (const range of options.ranges) {
    syntaxTree(state).iterate({
      from: range.from,
      to: range.to,
      enter(ref) {
        const name = ref.name;
        const found = /^(ATX|Setext)Heading([1-6])$/.exec(name);
        const styled = STYLED[name];
        if (!found && !styled && !HANDLED.has(name)) return;
        if (found && state.facet(inlineOnly)) return;
        // A node may reach into two visible ranges.
        const key = `${name}:${ref.from}:${ref.to}`;
        if (seen.has(key)) return;
        seen.add(key);
        const node = ref.node;
        if (found) {
          heading(node, Number(found[2]) as HeadingLevel, found[1] === "Setext");
        } else if (styled) {
          const shown = touches(node.from, node.to);
          mark(node.from, node.to, styled.class);
          for (const child of node.getChildren(styled.marks)) syntax(child.from, child.to, shown);
        } else if (name === "Link") {
          link(node);
        } else if (name === "Autolink") {
          const shown = touches(node.from, node.to);
          for (const child of node.getChildren("LinkMark")) syntax(child.from, child.to, shown);
        } else if (name === "URL") {
          const parent = node.parent?.name;
          if (parent !== "Link" && parent !== "Image") mark(node.from, node.to, md.link);
        } else if (name === "Image") {
          const marks = node.getChildren("LinkMark");
          const url = node.getChild("URL");
          if (url && marks.length >= 2 && !touches(node.from, node.to) && oneLine(node.from, node.to)) {
            const { alt, size } = splitImageAlt(text(marks[0].to, marks[1].from));
            picture(node, text(url.from, url.to), alt, size);
          }
          return false;
        } else if (name === "Wikilink") {
          wikilink(node);
        } else if (name === "Embed") {
          const link = parseWikilink(text(node.from + 3, node.to - 2));
          if (isImageTarget(link.target) && !touches(node.from, node.to))
            picture(node, link.target, link.target, link.size);
          else mark(node.from, node.to, md.embed);
        } else if (name === "Hashtag") {
          mark(node.from, node.to, md.tag);
        } else if (name === "InlineMath") {
          inlineMath(node);
        } else if (name === "ListMark") {
          listMark(node);
        } else if (name === "TaskMarker") {
          if (!touches(node.from, node.to))
            out.push(
              Decoration.replace({
                widget: new TaskWidget(text(node.from + 1, node.from + 2) !== " "),
              }).range(node.from, node.to),
            );
        } else if (name === "Blockquote") {
          lines(node.from, node.to, md.quote);
        } else if (name === "QuoteMark") {
          const space = text(node.to, node.to + 1) === " " ? 1 : 0;
          if (!onLine(node.from)) syntax(node.from, node.to + space, false);
          else syntax(node.from, node.to, true);
        } else if (name === "FencedCode") {
          const shown = touches(node.from, node.to);
          lines(node.from, node.to, "md-code-line");
          const info = node.getChild("CodeInfo");
          const fences = node.getChildren("CodeMark");
          for (const child of fences) syntax(child.from, child.to, shown);
          if (info) mark(info.from, info.to, md.syntax);
          // A fence with nothing left to show is the block's padding, not an empty row.
          if (!shown)
            fences.forEach((fence, i) => {
              if (i > 0 || !info) lineClass(fence.from, "md-fence");
            });
        } else if (name === "HorizontalRule") {
          if (!touches(node.from, node.to)) out.push(divider.range(node.from, node.to));
        } else if (name === "FootnoteDefinition") {
          lines(node.from, node.to, md.footnoteDef);
        }
        return undefined;
      },
    });
  }
  return Decoration.set(out, true);
}

/** Set once the editor has been used; syntax is not revealed at the cursor before that. */
export const revealSyntax = StateEffect.define<null>();

export const revealed = StateField.define<boolean>({
  create: () => false,
  update: (value, tr) =>
    value ||
    tr.isUserEvent("select") ||
    (tr.docChanged && !tr.annotation(external)) ||
    tr.effects.some((e) => e.is(revealSyntax)),
});

const rebuild = StateEffect.define<null>();

const plugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    /** While a button is down the text must not move under the pointer. */
    private pointer = false;

    constructor(private readonly view: EditorView) {
      this.decorations = this.build();
      view.dom.ownerDocument.addEventListener("mouseup", this.release);
    }

    build() {
      return previewDecorations(this.view.state, {
        reveal: this.view.state.field(revealed),
        ranges: this.view.visibleRanges,
      });
    }

    update(update: ViewUpdate) {
      // Replacing text next to an input method's composition would break it off.
      if (this.pointer || update.view.composing) {
        this.decorations = this.decorations.map(update.changes);
        return;
      }
      if (
        update.docChanged ||
        update.viewportChanged ||
        update.selectionSet ||
        syntaxTree(update.startState) !== syntaxTree(update.state) ||
        update.startState.field(revealed) !== update.state.field(revealed) ||
        update.startState.facet(linkExists) !== update.state.facet(linkExists) ||
        update.transactions.some((tr) => tr.effects.some((e) => e.is(rebuild)))
      )
        this.decorations = this.build();
    }

    press(event: MouseEvent) {
      if (event.button === 0) this.pointer = true;
    }

    refresh() {
      if (this.view.dom.isConnected) this.view.dispatch({ effects: rebuild.of(null) });
    }

    readonly release = () => {
      if (!this.pointer) return;
      this.pointer = false;
      this.refresh();
    };

    destroy() {
      this.view.dom.ownerDocument.removeEventListener("mouseup", this.release);
    }
  },
  {
    decorations: (value) => value.decorations,
    eventHandlers: {
      mousedown(event) {
        this.press(event);
      },
      compositionend() {
        // The editor still counts as composing during this event.
        setTimeout(() => this.refresh(), 50);
      },
    },
  },
);

export const livePreview = [
  revealed,
  EditorView.focusChangeEffect.of((_state, focusing) => (focusing ? revealSyntax.of(null) : null)),
  plugin,
];
