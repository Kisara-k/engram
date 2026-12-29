// @vitest-environment jsdom
import { EditorView } from "@codemirror/view";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type AtHandIdea } from "../../core/api";
import { useStore } from "../../core/store";
import { Markdown } from "../../design/Markdown";
import { NoteEditor } from "../notes/editor";
import { AtHand } from "./AtHand";
import { linksOf, paragraphOf, PAUSE } from "./paragraph";

const PATH = "Journal/2026-12-29.md";
const NOTE = "---\ntype: journal\n---\n# Day\n\nSlept badly\nbefore the test.\n\nSee [[Cues|this]].\n";
const idea = (name: string): AtHandIdea => ({
  idea: { path: `Ideas/${name}.md`, name, kind: "idea" },
  link: name,
  reason: "Also about sleep and test",
});

// jsdom measures nothing.
globalThis.DOMRect ??= class {
  constructor(
    readonly x = 0,
    readonly y = 0,
    readonly width = 0,
    readonly height = 0,
  ) {}
  get top() {
    return this.y;
  }
  get bottom() {
    return this.y + this.height;
  }
} as unknown as typeof DOMRect;
Range.prototype.getClientRects ??= () => [] as unknown as DOMRectList;

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function open() {
  const changed = vi.fn();
  const shown = render(
    <>
      <NoteEditor path={PATH} text={NOTE} hash="h" mode="live" onChange={changed} onSaved={() => {}} />
      <AtHand path={PATH} />
    </>,
  );
  const view = EditorView.findFromDOM(shown.container.querySelector<HTMLElement>(".cm-editor")!)!;
  const type = (insert: string, at: number) =>
    act(() => {
      view.dispatch({
        changes: { from: at, insert },
        selection: { anchor: at + insert.length },
        userEvent: "input.type",
      });
    });
  return { view, type };
}
const pause = (ms = PAUSE) => act(() => vi.advanceTimersByTimeAsync(ms));

describe("what is at hand", () => {
  it("takes the lines around the cursor as the paragraph", () => {
    const lines = NOTE.split("\n");
    expect(paragraphOf(lines, 6)).toBe("Slept badly\nbefore the test.");
    expect(paragraphOf(lines, 3)).toBe("");
    expect(paragraphOf(lines, 4)).toBe("");
    expect(linksOf("[[A|b]] [[C#d]] ![[E]]")).toEqual(["A", "C", "E"]);
  });

  it("asks only after a pause, with the paragraph and the links as they are on screen", async () => {
    const asked = vi.spyOn(api, "atHand").mockResolvedValue([idea("Sleep before a test")]);
    const { type } = open();
    const at = NOTE.indexOf("badly") + 5;
    type(" and", at);
    await pause(PAUSE - 100);
    type(" late", at + 4);
    await pause(PAUSE - 100);
    expect(asked).not.toHaveBeenCalled();
    await pause(100);
    expect(asked).toHaveBeenCalledTimes(1);
    expect(asked).toHaveBeenCalledWith(PATH, "Slept badly and late\nbefore the test.", ["Cues"], []);
    expect(screen.getByText("Also about sleep and test")).toBeTruthy();
  });

  it("does not change while typing goes on", async () => {
    let answer: (found: AtHandIdea[]) => void = () => {};
    vi.spyOn(api, "atHand").mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const { type } = open();
    type("x", NOTE.indexOf("badly"));
    await pause();
    fireEvent.keyDown(window, { key: "a" });
    await act(async () => answer([idea("Late")]));
    expect(screen.queryByText("Late")).toBeNull();
  });

  it("opens in the peek, puts the link at the cursor and forgets what is not wanted here", async () => {
    const asked = vi.spyOn(api, "atHand").mockResolvedValue([idea("One"), idea("Two")]);
    const peek = vi.fn().mockResolvedValue(undefined);
    useStore.setState({ openPeek: peek });
    const { view, type } = open();
    const at = NOTE.indexOf("badly") + 5;
    type("!", at);
    await pause();
    fireEvent.click(screen.getByText("One"));
    expect(peek).toHaveBeenCalledWith("Ideas/One.md");
    fireEvent.click(screen.getByRole("button", { name: "Insert link to One" }));
    expect(view.state.doc.toString()).toContain("Slept badly! [[One]]\n");
    expect(screen.queryByRole("button", { name: "Insert link to One" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Not this: Two" }));
    expect(screen.queryByRole("region", { name: "At hand" })).toBeNull();
    await pause();
    expect(asked.mock.lastCall?.[3]).toEqual(["Ideas/Two.md"]);
  });

  it("takes the paragraph a third down the view of a text being read, and offers no link there", async () => {
    const asked = vi.spyOn(api, "atHand").mockResolvedValue([idea("One")]);
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      if (this.className === "note-body") return new DOMRect(0, 0, 100, 300);
      const text = this.textContent ?? "";
      return new DOMRect(0, text.startsWith("First") ? -50 : text.startsWith("Second") ? 60 : 200, 100, 90);
    });
    render(
      <div className="main item">
        <div className="note-body">
          <Markdown text={"# Day\n\nFirst one.\n\nSecond one.\n\nThird one."} from={PATH} />
        </div>
        <AtHand path={PATH} />
      </div>,
    );
    await pause();
    expect(asked).toHaveBeenCalledWith(PATH, "Second one.", [], []);
    expect(screen.getByText("One")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Insert link to One" })).toBeNull();
    // Still at the same paragraph: nothing is asked again.
    fireEvent.scroll(window);
    await pause();
    expect(asked).toHaveBeenCalledTimes(1);
  });

  it("says nothing when it cannot look", async () => {
    vi.spyOn(api, "atHand").mockRejectedValue(new Error("no"));
    const { type } = open();
    type("x", NOTE.indexOf("badly"));
    await pause();
    expect(screen.queryByRole("region", { name: "At hand" })).toBeNull();
  });
});
