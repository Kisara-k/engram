// @vitest-environment jsdom
import { startCompletion, currentCompletions } from "@codemirror/autocomplete";
import { EditorView } from "@codemirror/view";
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useStore } from "../../../core/store";
import { MarkdownInput, type MarkdownInputHandle, type MarkdownInputProps } from "./MarkdownInput.tsx";

afterEach(cleanup);

function open(extra: Partial<MarkdownInputProps> = {}) {
  const ref = createRef<MarkdownInputHandle>();
  const props: MarkdownInputProps = {
    value: "",
    label: "Instruction",
    onChange: vi.fn(),
    onSubmit: vi.fn(),
    ...extra,
  };
  const shown = render(<MarkdownInput {...props} ref={ref} />);
  const view = EditorView.findFromDOM(shown.container.querySelector<HTMLElement>(".cm-editor")!)!;
  const rerender = (next: Partial<MarkdownInputProps>) =>
    shown.rerender(<MarkdownInput {...props} {...next} ref={ref} />);
  const text = () => view.state.doc.toString();
  const type = (insert: string) =>
    act(() => {
      const at = view.state.selection.main.head;
      view.dispatch({
        changes: { from: at, insert },
        selection: { anchor: at + insert.length },
        userEvent: "input.type",
      });
    });
  const enter = (modifiers: { shiftKey?: boolean; ctrlKey?: boolean } = {}) =>
    act(() => {
      fireEvent.keyDown(view.contentDOM, { key: "Enter", code: "Enter", keyCode: 13, ...modifiers });
    });
  const paste = (pasted: string) =>
    act(() => {
      fireEvent.paste(view.contentDOM, {
        clipboardData: { getData: (type: string) => (type === "text/plain" ? pasted : ""), files: [] },
      });
    });
  return { props, ref, view, rerender, text, type, enter, paste, shown };
}

describe("submitting", () => {
  it("sends on Enter and starts a line on Shift+Enter", () => {
    const { type, enter, text, props } = open();
    type("- one");
    enter({ shiftKey: true });
    expect(text()).toBe("- one\n- ");
    expect(props.onSubmit).not.toHaveBeenCalled();
    type("two");
    enter();
    expect(props.onSubmit).toHaveBeenCalledWith("- one\n- two");
    expect(text()).toBe("- one\n- two");
  });

  it("leaves Enter as a new line where asked, and sends on Ctrl+Enter", () => {
    const { type, enter, text, props } = open({ submitOnEnter: false });
    type("a");
    enter();
    expect(text()).toBe("a\n");
    expect(props.onSubmit).not.toHaveBeenCalled();
    enter({ ctrlKey: true });
    expect(props.onSubmit).toHaveBeenCalledWith("a\n");
  });

  it("sends nothing when blank or disabled", () => {
    const blank = open({ value: "  \n " });
    blank.enter();
    expect(blank.props.onSubmit).not.toHaveBeenCalled();
    const off = open({ value: "text", disabled: true });
    off.enter({ ctrlKey: true });
    expect(off.props.onSubmit).not.toHaveBeenCalled();
    expect(off.view.contentDOM.getAttribute("contenteditable")).toBe("false");
  });
});

describe("pasting", () => {
  const pasted = "# Title\t\n\n  * spaced   out **bold**\n---\nhttps://example.org/a_b?c=[[d]]  \n";

  it("keeps the text exactly", () => {
    const { paste, text, props } = open();
    paste(pasted);
    expect(text()).toBe(pasted);
    expect(props.onChange).toHaveBeenLastCalledWith(pasted);
  });

  it("does not turn an address pasted over a selection into a link", () => {
    const { paste, text, view } = open({ value: "see this" });
    act(() => view.dispatch({ selection: { anchor: 4, head: 8 } }));
    paste("https://example.org");
    expect(text()).toBe("see https://example.org");
  });
});

describe("value, focus and names", () => {
  it("takes a new value without reporting it, the cursor staying at the end", () => {
    const { rerender, text, view, props, type } = open();
    type("abc");
    // As a caller does: holds what was reported, then clears it.
    rerender({ value: "abc" });
    vi.mocked(props.onChange).mockClear();
    rerender({ value: "" });
    expect(text()).toBe("");
    rerender({ value: "Summarise " });
    expect(view.state.selection.main.head).toBe(10);
    expect(props.onChange).not.toHaveBeenCalled();
  });

  it("shows its placeholder and name, and focuses through its handle", () => {
    const { ref, view, shown } = open({ placeholder: "Say what to do" });
    expect(shown.container.textContent).toContain("Say what to do");
    expect(view.contentDOM.getAttribute("aria-label")).toBe("Instruction");
    act(() => ref.current!.focus());
    expect(document.activeElement).toBe(view.contentDOM);
  });

  it("completes notes and tags", async () => {
    const listing = useStore.getState().listing;
    useStore.setState({
      listing: {
        ...listing,
        notes: [
          {
            path: "Alpha.md",
            name: "Alpha",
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
        tags: [{ tag: "learning", count: 1 }],
      },
    });
    const { type, view } = open();
    act(() => view.focus());
    for (const [typed, offered] of [
      ["see [[", "Alpha"],
      ["Alpha]] #le", "learning"],
    ]) {
      type(typed);
      act(() => void startCompletion(view));
      await vi.waitFor(() => expect(currentCompletions(view.state).map((c) => c.label)).toEqual([offered]));
    }
    useStore.setState({ listing });
  });
});

describe("with completion open", () => {
  const listing = () => ({
    ...useStore.getState().listing,
    notes: [
      {
        path: "Alpha.md",
        name: "Alpha",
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
  });
  const offered = async (view: EditorView) => {
    act(() => void startCompletion(view));
    await vi.waitFor(() => expect(currentCompletions(view.state)).toHaveLength(1));
    // The list takes keys a moment after it appears.
    await act(() => new Promise((done) => setTimeout(done, 100)));
  };

  it("takes the completion on the first Enter and sends on the second", async () => {
    const before = useStore.getState().listing;
    useStore.setState({ listing: listing() });
    const { type, enter, text, view, props } = open();
    act(() => view.focus());
    type("see [[Al");
    await offered(view);
    enter();
    expect(text()).toBe("see [[Alpha]]");
    expect(props.onSubmit).not.toHaveBeenCalled();
    enter();
    expect(props.onSubmit).toHaveBeenCalledWith("see [[Alpha]]");
    useStore.setState({ listing: before });
  });

  it("closes the list on Escape and keeps the text", async () => {
    const before = useStore.getState().listing;
    useStore.setState({ listing: listing() });
    const { type, text, view } = open();
    act(() => view.focus());
    type("see [[Al");
    await offered(view);
    const typed = text();
    act(() => void fireEvent.keyDown(view.contentDOM, { key: "Escape", code: "Escape", keyCode: 27 }));
    expect(currentCompletions(view.state)).toHaveLength(0);
    expect(text()).toBe(typed);
    useStore.setState({ listing: before });
  });
});
