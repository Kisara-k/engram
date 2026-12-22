// The compact live-preview editor for short text: an instruction, a follow-up, an answer, a pasted
// source. The same inline formatting as the note editor; the text stays exactly what was typed or
// pasted (line breaks become "\n", as in a text area).
import { closeBrackets } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, insertNewlineAndIndent } from "@codemirror/commands";
import { insertNewlineContinueMarkup, markdown } from "@codemirror/lang-markdown";
import { syntaxHighlighting } from "@codemirror/language";
import { Compartment, EditorState, type Extension, Prec } from "@codemirror/state";
import { drawSelection, EditorView, keymap, placeholder } from "@codemirror/view";
import { GFM } from "@lezer/markdown";
import { type CSSProperties, type Ref, useEffect, useImperativeHandle, useRef } from "react";
import { engramMarkdown } from "../../../core/markdown";
import { noteCompletion } from "./completion.ts";
import { inlineOnly, linkExists, livePreview } from "./preview.ts";
import { highlight, replaceDocument, external } from "./setup.ts";
import { useVaultNames } from "./vaultNames.ts";
import "./editor.css";

export interface MarkdownInputHandle {
  focus(): void;
}

export interface MarkdownInputProps {
  value: string;
  /** The user changed the text. Not called when `value` itself is what changed it. */
  onChange: (value: string) => void;
  /** Ctrl or Cmd+Enter, and Enter when `submitOnEnter`. Not called for blank or disabled input. */
  onSubmit?: (value: string) => void;
  /** Enter submits and Shift+Enter starts a line. False where Enter is a new line. Default true. */
  submitOnEnter?: boolean;
  /** The accessible name. */
  label: string;
  placeholder?: string;
  disabled?: boolean;
  /** Lines shown before the input scrolls. Default 8. */
  maxLines?: number;
  autoFocus?: boolean;
  className?: string;
  ref?: Ref<MarkdownInputHandle>;
}

const language = markdown({ extensions: [GFM, engramMarkdown], pasteURLAsLink: false });

const whenDisabled = (disabled: boolean): Extension =>
  disabled ? [EditorState.readOnly.of(true), EditorView.editable.of(false)] : [];

export function MarkdownInput(props: MarkdownInputProps) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const compartments = useRef({
    resolver: new Compartment(),
    disabled: new Compartment(),
    placeholder: new Compartment(),
    label: new Compartment(),
  });
  const { names, exists } = useVaultNames();
  const live = useRef({ props, names, exists });
  live.current = { props, names, exists };

  useEffect(() => {
    const parent = host.current;
    if (!parent) return;
    const { resolver, disabled, placeholder: hint, label } = compartments.current;
    const submit = () => {
      const { onSubmit, disabled: off } = live.current.props;
      if (!onSubmit) return false;
      const text = view.current?.state.doc.toString() ?? "";
      if (!off && text.trim() !== "") onSubmit(text);
      return true;
    };
    const created = new EditorView({
      parent,
      state: EditorState.create({
        doc: live.current.props.value,
        extensions: [
          // Before the submit keys, so that Enter takes a completion while its list is open.
          noteCompletion(() => live.current.names),
          Prec.highest(
            keymap.of([
              { key: "Mod-Enter", run: submit },
              {
                key: "Enter",
                run: () => live.current.props.submitOnEnter !== false && submit(),
                shift: (target) =>
                  live.current.props.submitOnEnter !== false &&
                  (insertNewlineContinueMarkup(target) || insertNewlineAndIndent(target)),
              },
            ]),
          ),
          history(),
          drawSelection(),
          EditorView.lineWrapping,
          closeBrackets(),
          language,
          syntaxHighlighting(highlight),
          livePreview,
          inlineOnly.of(true),
          resolver.of(linkExists.of(live.current.exists)),
          disabled.of(whenDisabled(!!live.current.props.disabled)),
          hint.of(placeholder(live.current.props.placeholder ?? "")),
          label.of(EditorView.contentAttributes.of({ "aria-label": live.current.props.label })),
          EditorView.contentAttributes.of({ spellcheck: "true" }),
          keymap.of([...defaultKeymap, ...historyKeymap]),
          EditorView.updateListener.of((update) => {
            if (!update.docChanged) return;
            if (update.transactions.every((tr) => !tr.docChanged || tr.annotation(external))) return;
            live.current.props.onChange(update.state.doc.toString());
          }),
        ],
      }),
    });
    view.current = created;
    if (live.current.props.autoFocus) created.focus();
    return () => {
      view.current = null;
      created.destroy();
    };
  }, []);

  useEffect(() => {
    const current = view.current;
    if (!current) return;
    const value = props.value.replace(/\r\n?/g, "\n");
    if (value === current.state.doc.toString()) return;
    // A cursor at the end stays at the end, so text put in from outside is typed after.
    const atEnd = current.state.selection.main.head === current.state.doc.length;
    current.dispatch(replaceDocument(current.state, value));
    if (atEnd) current.dispatch({ selection: { anchor: current.state.doc.length } });
  }, [props.value]);

  useEffect(() => {
    view.current?.dispatch({
      effects: [
        compartments.current.resolver.reconfigure(linkExists.of(exists)),
        compartments.current.disabled.reconfigure(whenDisabled(!!props.disabled)),
        compartments.current.placeholder.reconfigure(placeholder(props.placeholder ?? "")),
        compartments.current.label.reconfigure(
          EditorView.contentAttributes.of({ "aria-label": props.label }),
        ),
      ],
    });
  }, [exists, props.disabled, props.placeholder, props.label]);

  useImperativeHandle(props.ref, () => ({ focus: () => view.current?.focus() }), []);

  return (
    <div
      ref={host}
      className={["md-input", props.disabled && "md-input-disabled", props.className]
        .filter(Boolean)
        .join(" ")}
      style={{ "--md-input-lines": props.maxLines ?? 8 } as CSSProperties}
    />
  );
}
