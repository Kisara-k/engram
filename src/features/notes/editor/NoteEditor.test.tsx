// @vitest-environment jsdom
import { undo } from "@codemirror/commands";
import { ensureSyntaxTree } from "@codemirror/language";
import { EditorView } from "@codemirror/view";
import { act, cleanup, render } from "@testing-library/react";
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useStore } from "../../../core/store";
import { NoteEditor, type NoteEditorHandle, type NoteEditorProps } from "./NoteEditor.tsx";

afterEach(cleanup);

const NOTE = "---\ntype: note\n---\n# Title\n\nSome **bold** text and [[Gone]].\n";

function open(extra: Partial<NoteEditorProps> = {}) {
  const ref = createRef<NoteEditorHandle>();
  const props: NoteEditorProps = {
    path: "a.md",
    text: NOTE,
    hash: "h1",
    mode: "live",
    onChange: vi.fn(),
    onSaved: vi.fn(),
    ...extra,
  };
  const shown = render(<NoteEditor {...props} ref={ref} />);
  const view = () => EditorView.findFromDOM(shown.container.querySelector<HTMLElement>(".cm-editor")!)!;
  ensureSyntaxTree(view().state, view().state.doc.length, 5000);
  const rerender = (next: Partial<NoteEditorProps>) =>
    shown.rerender(<NoteEditor {...props} {...next} ref={ref} />);
  const content = () => shown.container.querySelector(".cm-content")!.textContent ?? "";
  /** As the user: typing or deleting at the cursor. */
  const type = (insert: string, at = view().state.selection.main.head) =>
    act(() => {
      view().dispatch({
        changes: { from: at, insert },
        selection: { anchor: at + insert.length },
        userEvent: "input.type",
      });
    });
  return { props, ref, view, content, type, rerender };
}

const body = NOTE.indexOf("# Title");

describe("the note editor in live preview", () => {
  it("hides the YAML block and starts below it, showing no syntax before it is used", () => {
    const { view, content } = open();
    expect(content()).not.toContain("type: note");
    expect(content()).toContain("Title");
    expect(content()).not.toContain("**");
    expect(content()).not.toContain("# ");
    expect(view().state.selection.main.head).toBe(body);
  });

  it("shows the syntax of the element the cursor moves into", () => {
    const { view, content } = open();
    act(() => view().dispatch({ selection: { anchor: NOTE.indexOf("bold") }, userEvent: "select" }));
    expect(content()).toContain("**bold**");
    expect(content()).not.toContain("# Title");
  });

  it("waits for the button to be released before revealing", () => {
    const { view, content } = open();
    act(() => {
      view().contentDOM.dispatchEvent(new MouseEvent("mousedown", { button: 0, bubbles: true }));
      view().dispatch({ selection: { anchor: NOTE.indexOf("bold") }, userEvent: "select.pointer" });
    });
    expect(content()).not.toContain("**");
    act(() => {
      document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
    });
    expect(content()).toContain("**bold**");
  });

  it("keeps the cursor and every deletion out of the hidden block", () => {
    const { view, props } = open();
    act(() => view().dispatch({ selection: { anchor: 0, head: NOTE.length }, userEvent: "select" }));
    expect(view().state.selection.main.from).toBe(body);
    act(() => view().dispatch({ changes: { from: body - 1, to: body }, userEvent: "delete.backward" }));
    expect(view().state.doc.toString()).toBe(NOTE);
    expect(props.onChange).not.toHaveBeenCalled();
  });

  it("reports the user's edits in the file's own line endings with their base version", () => {
    const crlf = NOTE.replace(/\n/g, "\r\n");
    const { type, props, view } = open({ text: crlf });
    type("x", view().state.doc.length);
    expect(props.onChange).toHaveBeenCalledWith(`${crlf}x`, "h1");
  });

  it("applies a new version in place, keeping the cursor and undo", () => {
    const { ref, view, type, props } = open();
    type("Hello ", body + "# Title\n\n".length);
    const changed = view().state.doc.toString().replace("type: note", "type: idea");
    vi.mocked(props.onChange).mockClear();

    act(() => ref.current!.applyText(changed, "h2"));
    expect(view().state.doc.toString()).toBe(changed);
    expect(view().state.sliceDoc(0, view().state.selection.main.head).endsWith("Hello ")).toBe(true);
    expect(props.onSaved).toHaveBeenCalledWith("h2");
    expect(props.onChange).not.toHaveBeenCalled();

    act(() => void undo(view()));
    expect(view().state.doc.toString()).toBe(NOTE.replace("type: note", "type: idea"));
    expect(props.onChange).toHaveBeenLastCalledWith(view().state.doc.toString(), "h2");
  });

  it("takes a saved hash without replacing what was typed since", () => {
    const { rerender, type, view, props } = open();
    type("x", view().state.doc.length);
    rerender({ hash: "h2", text: NOTE });
    expect(view().state.doc.toString()).toBe(`${NOTE}x`);
    expect(props.onSaved).not.toHaveBeenCalled();
    rerender({ hash: "h3", text: `${NOTE}x` });
    expect(props.onSaved).toHaveBeenCalledWith("h3");
  });

  it("rebuilds for another note", () => {
    const { rerender, content, view } = open();
    rerender({ path: "b.md", text: "Other\n", hash: "h9" });
    expect(content()).toContain("Other");
    expect(undo(view())).toBe(false);
  });

  it("resolves links again when the vault's listing changes", () => {
    const { view } = open();
    const dimmed = () => view().dom.querySelector(".md-unresolved")?.textContent;
    expect(dimmed()).toBe("Gone");
    const listing = useStore.getState().listing;
    act(() =>
      useStore.setState({
        listing: {
          ...listing,
          notes: [
            {
              path: "Gone.md",
              name: "Gone",
              folder: "",
              kind: "note",
              mtime: 0,
              words: 0,
              tags: [],
              aliases: [],
              excerpt: "",
              item: true,
            },
          ],
        },
      }),
    );
    expect(dimmed()).toBeUndefined();
    act(() => useStore.setState({ listing }));
  });
});

describe("source mode", () => {
  it("is the same document with everything as typed, and switching keeps it", () => {
    const { content, rerender, view } = open({ mode: "source" });
    expect(content()).toContain("type: note");
    expect(content()).toContain("**bold**");
    act(() => view().dispatch({ selection: { anchor: 5 }, userEvent: "select" }));
    const before = view();
    rerender({ mode: "live" });
    expect(view()).toBe(before);
    expect(content()).not.toContain("type: note");
    expect(view().state.selection.main.head).toBe(body);
    rerender({ mode: "source" });
    expect(content()).toContain("type: note");
  });
});
