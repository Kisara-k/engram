// The Markdown source editor (CodeMirror 6): frontmatter-aware highlighting, [[wikilink]] and #tag
// completion, and Ctrl+click to follow a link.
import {
  autocompletion,
  closeBrackets,
  type Completion,
  type CompletionContext,
} from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { yamlFrontmatter } from "@codemirror/lang-yaml";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  drawSelection,
  EditorView,
  keymap,
  MatchDecorator,
  placeholder,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { tags as t } from "@lezer/highlight";
import { useEffect, useRef } from "react";

// Looks are in notes.css, as classes.
const highlight = HighlightStyle.define([
  { tag: t.heading1, class: "cm-h1" },
  { tag: t.heading2, class: "cm-h2" },
  { tag: t.heading3, class: "cm-h3" },
  { tag: t.heading4, class: "cm-h4" },
  { tag: t.heading5, class: "cm-h5" },
  { tag: t.heading6, class: "cm-h6" },
  { tag: t.strong, class: "cm-strong" },
  { tag: t.emphasis, class: "cm-emphasis" },
  { tag: t.strikethrough, class: "cm-struck" },
  { tag: [t.link, t.url], class: "cm-url" },
  { tag: t.monospace, class: "cm-code" },
  { tag: t.quote, class: "cm-quoted" },
  { tag: [t.processingInstruction, t.meta, t.contentSeparator], class: "cm-syntax" },
  { tag: [t.propertyName, t.definition(t.propertyName)], class: "cm-key" },
  { tag: t.comment, class: "cm-remark" },
]);

const wikiMatcher = new MatchDecorator({
  regexp: /\[\[[^[\]\n]+\]\]/g,
  decoration: Decoration.mark({ class: "cm-wikilink" }),
});
const tagMatcher = new MatchDecorator({
  regexp: /(?<=^|\s)#[\p{L}_/-][\p{L}\p{N}_/-]*/gu,
  decoration: Decoration.mark({ class: "cm-tag" }),
});
const marks = (matcher: MatchDecorator) =>
  ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = matcher.createDeco(view);
      }
      update(update: ViewUpdate) {
        this.decorations = matcher.updateDeco(update, this.decorations);
      }
    },
    { decorations: (v) => v.decorations },
  );

export interface EditorNames {
  notes: { name: string; detail: string }[];
  tags: string[];
}

export function Editor(props: {
  /** Changes when a different note (or a version from disk) must replace the editor's text. */
  docKey: string;
  value: string;
  names: EditorNames;
  onChange: (text: string) => void;
  onFollow: (target: string) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const live = useRef(props);
  live.current = props;

  useEffect(() => {
    if (!host.current) return;
    const complete = (context: CompletionContext) => {
      const link = context.matchBefore(/\[\[[^[\]|#\n]*/);
      if (link) {
        const options: Completion[] = live.current.names.notes.map((n) => ({
          label: n.name,
          detail: n.detail,
          apply: (v, _c, from, to) => {
            const closed = v.state.sliceDoc(to, to + 2) === "]]";
            v.dispatch({
              changes: { from, to, insert: closed ? n.name : `${n.name}]]` },
              selection: { anchor: from + n.name.length + 2 },
            });
          },
        }));
        return { from: link.from + 2, options, validFor: /^[^[\]|#\n]*$/ };
      }
      const tag = context.matchBefore(/(?<=^|\s)#[\p{L}\p{N}_/-]*/u);
      if (tag && (tag.to - tag.from > 1 || context.explicit)) {
        return {
          from: tag.from + 1,
          options: live.current.names.tags.map((label) => ({ label, type: "keyword" })),
          validFor: /^[\p{L}\p{N}_/-]*$/u,
        };
      }
      return null;
    };
    const state = EditorState.create({
      doc: live.current.value,
      extensions: [
        history(),
        drawSelection(),
        EditorView.lineWrapping,
        closeBrackets(),
        autocompletion({ override: [complete], icons: false, activateOnTyping: true }),
        yamlFrontmatter({ content: markdown() }),
        syntaxHighlighting(highlight),
        marks(wikiMatcher),
        marks(tagMatcher),
        placeholder("Write here. Type [[ to link another note."),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        EditorView.contentAttributes.of({ "aria-label": "Note text", spellcheck: "true" }),
        EditorView.updateListener.of((u) => {
          if (u.docChanged) live.current.onChange(u.state.doc.toString());
        }),
        EditorView.domEventHandlers({
          mousedown(event, v) {
            if (!(event.ctrlKey || event.metaKey)) return false;
            const pos = v.posAtCoords({ x: event.clientX, y: event.clientY });
            if (pos === null) return false;
            const line = v.state.doc.lineAt(pos);
            for (const m of line.text.matchAll(/\[\[([^[\]|#\n]+)[^[\]\n]*\]\]/g)) {
              const start = line.from + (m.index ?? 0);
              if (pos >= start && pos <= start + m[0].length) {
                event.preventDefault();
                live.current.onFollow(m[1].trim());
                return true;
              }
            }
            return false;
          },
        }),
      ],
    });
    const created = new EditorView({ state, parent: host.current });
    view.current = created;
    const goto = (e: Event) => {
      // The outline belongs to the page behind the peek.
      if (created.dom.closest(".ui-side-panel")) return;
      const line = Math.min((e as CustomEvent<number>).detail, created.state.doc.lines);
      const at = created.state.doc.line(Math.max(1, line)).from;
      created.dispatch({
        selection: { anchor: at },
        effects: EditorView.scrollIntoView(at, { y: "start", yMargin: 24 }),
      });
      created.focus();
    };
    window.addEventListener("engram:goto-line", goto);
    return () => {
      window.removeEventListener("engram:goto-line", goto);
      created.destroy();
      view.current = null;
    };
    // The editor is rebuilt only for another document; later values arrive through the effect below.
  }, [props.docKey]);

  // Text replaced from outside the editor (a link inserted from the panel).
  useEffect(() => {
    const v = view.current;
    if (v && props.value !== v.state.doc.toString()) {
      v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: props.value } });
    }
  }, [props.value]);

  return <div ref={host} className="note-editor" />;
}
