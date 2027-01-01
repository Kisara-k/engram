// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type AppInfo, type NoteDoc, type PageContext, type Reading } from "../../core/api";
import { finishReading, keepReadingPlace, readingPlace } from "../../core/reading";
import { useStore } from "../../core/store";
import { ReadingSection } from "../pages/source/ReadingSection";
import { ReaderView } from "./ReaderView";
import { currentToasts } from "../../theme-kit/ui/toast";

const PATH = "Library/Book/02 Sleep.md";
const count = 60;
const body = [
  "## Sleep",
  "Sleep makes **new memories** last, and ==this part== is marked. ^p1",
  ...Array.from({ length: count - 1 }, (_, i) => `Paragraph ${i + 2}. ${"word ".repeat(60)}^p${i + 2}`),
].join("\n\n");
const doc = (content: string): NoteDoc =>
  ({
    meta: { path: PATH, name: "02 Sleep", kind: "source-text", folder: "Library/Book", tags: [] },
    content: `---\ntype: source-text\n---\n${content}`,
    hash: content,
    properties: [],
    frontmatter_broken: false,
  }) as unknown as NoteDoc;
const part = (path: string, title: string, ideas: number) => ({ path, title, words: 1, ideas });
const reading: Reading = {
  source: { path: "Sources/Book.md", name: "Book", kind: "source" },
  parts: [part("Library/Book/01 Start.md", "Start", 0), part(PATH, "Sleep", 2), part("L/3.md", "Dreams", 1)],
  beside: [
    { idea: { path: "Ideas/A.md", name: "Sleep keeps memories", kind: "idea" }, block: "p1", what: "idea" },
    { idea: { path: "Ideas/B.md", name: "Rest helps", kind: "idea" }, block: "p2", what: "evidence" },
  ],
};

const initial = useStore.getState();
let shown: string[] = [];
beforeEach(() => {
  localStorage.clear();
  shown = [];
  useStore.setState({ ...initial, place: { at: "item", path: PATH }, trail: [{ at: "home" }] }, true);
  vi.spyOn(api, "read").mockResolvedValue(doc(body));
  vi.spyOn(api, "reading").mockResolvedValue(reading);
  Element.prototype.scrollIntoView = function (this: HTMLElement) {
    shown.push(this.dataset.at ?? "?");
  };
});
afterEach(() => {
  cleanup();
  window.getSelection()?.removeAllRanges();
  vi.restoreAllMocks();
});

const piece = (id: string) => document.querySelector<HTMLElement>(`[data-block="${id}"]`)!;
const opened = async () => {
  const view = render(<ReaderView path={PATH} onRaw={() => {}} />);
  await screen.findByRole("heading", { level: 1, name: "Sleep" });
  await screen.findByText("Sleep keeps memories");
  return view;
};
/** The browser's layout: `id` stands at the top of the view. */
const standAt = (id: string) => {
  const at = Number(piece(id).dataset.at);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const own = (this as HTMLElement).dataset?.at;
    const last = this.querySelector("[data-at]:last-child")?.getAttribute("data-at");
    const n = own ?? (this.matches(".read-group") ? last : undefined);
    const bottom = n === undefined || n === null ? 500 : (Number(n) - at + 1) * 100;
    return { top: 0, left: 0, width: 0, height: 500, bottom, right: 0 } as DOMRect;
  });
};
const scroll = async () => {
  fireEvent.scroll(document.querySelector(".reading-body")!);
  await act(() => new Promise((done) => setTimeout(done, 450)));
};
const select = (from: Node, start: number, to: Node, end: number) => {
  const range = document.createRange();
  range.setStart(from, start);
  range.setEnd(to, end);
  const selection = window.getSelection()!;
  selection.removeAllRanges();
  selection.addRange(range);
  fireEvent.pointerUp(document.body);
};
const strong = () => piece("p1").querySelector("strong")!.firstChild!;

describe("the reading view", () => {
  it("shows the text by chapter, with the ideas beside the passages they rest on", async () => {
    const open = vi.fn(async () => {});
    useStore.setState({ open });
    await opened();
    await waitFor(() => expect(piece(`p${count}`)).toBeTruthy());
    expect(within(piece("p1")).getByText("Sleep keeps memories")).toBeTruthy();
    expect(within(piece("p2")).getByText("Evidence")).toBeTruthy();
    expect(piece("p3").classList).not.toContain("rests");
    fireEvent.click(screen.getByText("Rest helps"));
    expect(open).toHaveBeenLastCalledWith("Ideas/B.md");
    fireEvent.click(screen.getByRole("button", { name: "Next: Dreams" }));
    expect(open).toHaveBeenLastCalledWith("L/3.md");
    fireEvent.click(screen.getByRole("button", { name: "Chapters" }));
    fireEvent.click(await screen.findByRole("menuitemcheckbox", { name: "1. Start" }));
    expect(open).toHaveBeenLastCalledWith("Library/Book/01 Start.md");
  });

  it("goes on where the reader stopped, and keeps the place while scrolling", async () => {
    keepReadingPlace({ path: PATH, block: "p30", part: 0.5, at: 1 });
    await opened();
    expect(shown).toContain(piece("p30").dataset.at);
    expect(document.querySelector(".lit")).toBeNull();
    await waitFor(() => expect(piece("p40")).toBeTruthy());
    standAt("p40");
    await scroll();
    expect(readingPlace(PATH)?.block).toBe("p40");
    expect(readingPlace(PATH)!.part).toBeCloseTo(39 / count, 1);
    standAt("p1");
    await scroll();
    expect(readingPlace(PATH)).toBeNull();
  });

  it("drops the place at the end", async () => {
    keepReadingPlace({ path: PATH, block: "p30", part: 0.5, at: 1 });
    await opened();
    await waitFor(() => expect(piece(`p${count}`)).toBeTruthy());
    standAt(`p${count - 1}`);
    await scroll();
    expect(readingPlace(PATH)).toBeNull();
  });

  it("lands lit at a linked passage, leaves the kept place alone and leads back", async () => {
    keepReadingPlace({ path: PATH, block: "p30", part: 0.5, at: 1 });
    const back = vi.fn(async () => {});
    useStore.setState({ back, place: { at: "item", path: PATH, anchor: "^p2" } });
    await opened();
    expect(piece("p2").classList).toContain("lit");
    expect(shown).toContain(piece("p2").dataset.at);
    await waitFor(() => expect(piece(`p${count}`)).toBeTruthy());
    standAt("p5");
    await scroll();
    expect(readingPlace(PATH)?.block).toBe("p30");
    fireEvent.click(screen.getByRole("button", { name: "Back to where you were" }));
    expect(back).toHaveBeenCalled();
    // Reading on from there makes it the place.
    standAt("p20");
    await scroll();
    expect(readingPlace(PATH)?.block).toBe("p20");
    expect(screen.queryByRole("button", { name: "Back to where you were" })).toBeNull();
  });

  it("leads back to the paragraph a jump inside the text started from", async () => {
    await opened();
    await waitFor(() => expect(piece(`p${count}`)).toBeTruthy());
    standAt("p7");
    act(() => useStore.setState({ place: { at: "item", path: PATH, anchor: "^p50" } }));
    expect(piece("p50").classList).toContain("lit");
    shown = [];
    fireEvent.click(screen.getByRole("button", { name: "Back to where you were" }));
    expect(shown[0]).toBe(piece("p7").dataset.at);
  });
});

describe("selected text", () => {
  it("is highlighted by its words and the letters before them", async () => {
    const add = vi.spyOn(api, "highlightAdd").mockResolvedValue(4);
    await opened();
    select(strong(), 4, piece("p2").querySelector("p")!.firstChild!, 9);
    fireEvent.click(await screen.findByRole("button", { name: "Highlight" }));
    await waitFor(() =>
      expect(add).toHaveBeenCalledWith(PATH, [
        { block: "p1", quote: "memories last, and this part is marked.", near: 13 },
        { block: "p2", quote: "Paragraph", near: 0 },
      ]),
    );
    expect(screen.queryByRole("toolbar")).toBeNull();
  });

  it("offers to remove a highlight that is clicked", async () => {
    const remove = vi.spyOn(api, "highlightRemove").mockResolvedValue(5);
    await opened();
    fireEvent.click(screen.getByText("this part"));
    fireEvent.click(await screen.findByRole("button", { name: "Remove highlight" }));
    await waitFor(() => expect(remove).toHaveBeenCalledWith(PATH, "p1", 28));
    await waitFor(() => expect(currentToasts().at(-1)?.undo).toBeDefined());
  });

  it("becomes an idea without a model, and a question for the Assistant", async () => {
    const make = vi.spyOn(api, "ideaFromPassage").mockResolvedValue("Ideas/New.md");
    const ask = vi.fn(async () => {});
    useStore.setState({ ask });
    await opened();
    select(strong(), 0, strong(), 12);
    fireEvent.click(await screen.findByRole("button", { name: "Make an idea" }));
    const dialog = screen.getByRole("dialog", { name: "Make an idea" });
    expect(within(dialog).getByText("new memories")).toBeTruthy();
    expect(within(dialog).queryByRole("button", { name: "Suggest a title" })).toBeNull();
    fireEvent.change(within(dialog).getByLabelText("What it says, as a claim"), {
      target: { value: "Sleep helps" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save the idea" }));
    await waitFor(() =>
      expect(make).toHaveBeenCalledWith(PATH, {
        title: "Sleep helps",
        words: "",
        topic: "",
        quote: "new memories",
        block: "p1",
      }),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    select(strong(), 0, strong(), 12);
    fireEvent.click(await screen.findByRole("button", { name: "Ask about this" }));
    expect(ask).toHaveBeenCalledWith(
      "About this passage from [[Library/Book/02 Sleep#^p1|Sleep]]:\n\n> new memories\n\n",
    );
  });

  it("gets a title from the model when there is one", async () => {
    useStore.setState({ info: { ai_ready: true } as AppInfo });
    vi.spyOn(api, "ideaTitle").mockResolvedValue("Sleep keeps what was learned");
    await opened();
    select(strong(), 0, strong(), 12);
    fireEvent.click(await screen.findByRole("button", { name: "Make an idea" }));
    fireEvent.click(screen.getByRole("button", { name: "Suggest a title" }));
    expect(await screen.findByDisplayValue("Sleep keeps what was learned")).toBeTruthy();
  });
});

describe("reading from the source's page", () => {
  it("goes on at the place, and lists the chapters with how far they were read", async () => {
    const open = vi.fn(async () => {});
    useStore.setState({ open });
    keepReadingPlace({ path: PATH, block: "p30", part: 0.43, at: 1 });
    finishReading("Library/Book/01 Start.md");
    const page = {
      item: reading.source,
      texts: reading.parts.map((p) => ({ path: p.path, edited: false })),
    } as unknown as PageContext;
    render(<ReadingSection page={page} />);
    expect(await screen.findByText("Sleep, 43%")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Continue reading" }));
    expect(open).toHaveBeenLastCalledWith(PATH);
    fireEvent.click(screen.getByRole("button", { name: "3 chapters" }));
    const rows = screen.getAllByRole("listitem").map((r) => r.textContent);
    expect(rows).toEqual(["StartRead", "Sleep43% read, 2 ideas", "Dreams1 idea"]);
  });
});
