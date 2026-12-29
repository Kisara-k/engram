// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type FoundSource, type SourceFile } from "../../core/api";
import { useStore } from "../../core/store";
import { AddSourceView } from "./AddSourceView";
import { addAddress, asAddress, initialDraft, useDraft } from "./draft";

const tauri = vi.hoisted(() => ({
  drop: null as null | ((e: { payload: { type: string; paths: string[] } }) => void),
  pick: vi.fn(),
}));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (fn: typeof tauri.drop) => {
      tauri.drop = fn;
      return () => {};
    },
  }),
}));
// The model check and the editor need the app and a layout, which jsdom lacks.
vi.mock("../models/state", () => ({
  ADD_SOURCE: [],
  ASSISTANT: [],
  useTaskProblem: () => null,
  openModels: () => {},
}));
vi.mock("../notes/editor", () => ({ MarkdownInput: () => null }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: tauri.pick }));

const source = (at: number, title: string, sections = 1): FoundSource => ({
  at,
  title,
  kind: "article",
  pictures: 0,
  sections: Array.from({ length: sections }, (_, i) => ({ title: `Part ${i + 1}`, words: 100, parts: 1 })),
});
const holding = (file: string | null, ...sources: FoundSource[]): SourceFile => ({
  file,
  sources,
  error: null,
});

/** Answers each file by its name; pasted text by "text". */
function reading(by: Record<string, SourceFile | Promise<SourceFile>>) {
  return vi.spyOn(api, "sourcePreview").mockImplementation(async (files) => [await by[files[0] ?? "text"]]);
}
const submitting = () => vi.spyOn(api, "requestSubmit").mockResolvedValue({} as never);
const drop = async (...paths: string[]) => {
  await waitFor(() => expect(tauri.drop).toBeTruthy());
  tauri.drop!({ payload: { type: "drop", paths } });
};
const add = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;

beforeEach(() => {
  tauri.drop = null;
  useDraft.setState(initialDraft);
  useStore.setState({ flushAll: async () => {}, go: async () => {}, fail: (e) => void expect(e).toBe(null) });
  vi.spyOn(api, "requestsList").mockResolvedValue([]);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("add a source", () => {
  it("takes several files, by dropping and by picker, and each can be removed", async () => {
    reading({
      "a.pdf": holding("a.pdf", source(0, "Alpha", 3)),
      "b.md": holding("b.md", source(0, "Beta")),
      "c.xyz": holding("c.xyz", source(0, "Gamma")),
    });
    const submit = submitting();
    render(<AddSourceView />);
    await drop("a.pdf", "b.md");
    tauri.pick.mockResolvedValue(["c.xyz"]);
    fireEvent.click(add("Add files"));
    expect(tauri.pick).toHaveBeenCalledWith({ multiple: true });
    await screen.findByRole("button", { name: "Add 3 sources" });
    expect(screen.getByText("Article, 300 words, 3 sections")).toBeTruthy();
    fireEvent.click(add("Remove c.xyz"));

    const alpha = within(screen.getByRole("group", { name: "a.pdf" }));
    fireEvent.change(alpha.getByRole("textbox", { name: "Title" }), { target: { value: "Alpha, revised" } });
    fireEvent.click(alpha.getByRole("checkbox", { name: "Part 2" }));
    fireEvent.click(add("Add 2 sources"));
    await waitFor(() => expect(submit).toHaveBeenCalled());
    expect(submit.mock.calls[0].slice(1)).toEqual([
      ["a.pdf", "b.md"],
      {
        sources: [
          { file: "a.pdf", at: 0, title: "Alpha, revised", sections: [0, 2] },
          { file: "b.md", at: 0 },
        ],
      },
    ]);
  });

  it("lists the conversations of an export, none chosen when there are many", async () => {
    const chats = Array.from({ length: 12 }, (_, i) => source(i, `Chat ${i + 1}`));
    reading({ "chats.json": holding("chats.json", ...chats) });
    const submit = submitting();
    render(<AddSourceView />);
    await drop("chats.json");
    await screen.findByText("12 conversations, 0 chosen");
    expect(add("Add source").disabled).toBe(true);

    const filter = screen.getByRole("searchbox", { name: "Filter the conversations of chats.json" });
    fireEvent.change(filter, { target: { value: "chat 1" } });
    fireEvent.click(add("Choose all: chats.json"));
    expect(screen.getByText("12 conversations, 4 chosen")).toBeTruthy();
    fireEvent.click(add("Choose none: chats.json"));
    fireEvent.change(filter, { target: { value: "" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Chat 3" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Chat 5" }));
    fireEvent.click(add("Add 2 sources"));
    await waitFor(() => expect(submit).toHaveBeenCalled());
    expect(submit.mock.calls[0][2]).toEqual({
      sources: [
        { file: "chats.json", at: 2 },
        { file: "chats.json", at: 4 },
      ],
    });
  });

  it("shows a file's error in place and keeps the rest usable", async () => {
    let slow!: (found: SourceFile) => void;
    reading({
      "bad.bin": { file: "bad.bin", sources: [], error: "no text in it" },
      "good.txt": new Promise((done) => (slow = done)),
    });
    render(<AddSourceView />);
    await drop("bad.bin", "good.txt");
    await screen.findByText("bad.bin could not be read: no text in it");
    expect(screen.getByText("Reading good.txt")).toBeTruthy();
    expect(add("Add source").disabled).toBe(true);
    slow(holding("good.txt", source(0, "Good")));
    await waitFor(() => expect(add("Add source").disabled).toBe(false));
  });

  it("adds pasted text beside a file as parts of one source", async () => {
    reading({
      "a.md": holding("a.md", source(0, "Alpha")),
      text: holding(null, source(0, "Notes")),
    });
    const attach = vi.spyOn(api, "attachText").mockResolvedValue("tmp/Notes.md");
    const submit = submitting();
    render(<AddSourceView />);
    await drop("a.md");
    useDraft.setState({ title: "Notes", text: "Some words" });
    fireEvent.click(await screen.findByRole("switch", { name: "These are parts of one source" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Title of the whole source" }), {
      target: { value: "The whole" },
    });
    fireEvent.click(add("Add source"));
    await waitFor(() => expect(submit).toHaveBeenCalled());
    expect(attach).toHaveBeenCalledWith("Notes", "Some words");
    expect(submit.mock.calls[0].slice(1)).toEqual([
      ["a.md", "tmp/Notes.md"],
      {
        sources: [
          { file: "a.md", at: 0 },
          { file: "tmp/Notes.md", at: 0 },
        ],
        together: "The whole",
      },
    ]);
  });

  it("says how many parts of a long source are read and passes on how much to take", async () => {
    const book = source(0, "Book", 3);
    book.sections = book.sections.map((s, i) => ({ ...s, words: 4000, parts: i + 1 }));
    reading({ "a.epub": holding("a.epub", book), "b.md": holding("b.md", source(0, "Short", 5)) });
    const submit = submitting();
    render(<AddSourceView />);
    await drop("b.md");
    await screen.findByText("Article, 500 words, 5 sections");
    expect(screen.queryByText(/parts will be read/)).toBeNull();
    await drop("a.epub");
    await screen.findByText(/^About 7 parts will be read/);
    fireEvent.click(within(screen.getByRole("group", { name: "a.epub" })).getByLabelText("Part 3"));
    expect(screen.getByText(/^About 4 parts will be read/)).toBeTruthy();
    fireEvent.click(add("Thorough"));
    fireEvent.click(add("Add 2 sources"));
    await waitFor(() => expect(submit).toHaveBeenCalled());
    expect(submit.mock.calls[0][2]?.depth).toBe("thorough");
  });

  it("drops an answer for text that has changed since", async () => {
    const answers: ((found: SourceFile[]) => void)[] = [];
    vi.spyOn(api, "sourcePreview").mockImplementation(() => new Promise((done) => answers.push(done)));
    render(<AddSourceView />);
    useDraft.setState({ text: "first" });
    await waitFor(() => expect(answers).toHaveLength(1));
    useDraft.setState({ text: "second words" });
    await waitFor(() => expect(answers).toHaveLength(2));
    answers[1]([holding(null, source(0, "Second", 2))]);
    await screen.findByText("Article, 200 words, 2 sections");
    answers[0]([holding(null, source(0, "First"))]);
    await new Promise((done) => setTimeout(done, 0));
    expect(screen.getByText("Article, 200 words, 2 sections")).toBeTruthy();
  });

  it("opens a web page once when asked and shows its text before it is added", async () => {
    const page = holding("C:/attachments/1/Focus.page", {
      ...source(0, "Focus"),
      address: "https://example.org/focus",
      text: "What the page says.",
    });
    const fetch = vi.spyOn(api, "pageFetch").mockResolvedValue(page);
    const discard = vi.spyOn(api, "pageDiscard").mockResolvedValue();
    const submit = submitting();
    render(<AddSourceView />);
    const field = screen.getByRole("textbox", { name: "Web address" });
    fireEvent.change(field, { target: { value: "https://example.org/focus" } });
    expect(fetch).not.toHaveBeenCalled();
    fireEvent.click(add("Get page"));
    expect(await screen.findByText("What the page says.")).toBeTruthy();
    fireEvent.click(add("Add source"));
    await waitFor(() => expect(submit).toHaveBeenCalled());
    expect(submit.mock.calls[0][1]).toEqual(["C:/attachments/1/Focus.page"]);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(discard).not.toHaveBeenCalled();
  });

  it("offers to open a pasted address, says why a page gave nothing, and forgets a removed page", async () => {
    reading({ text: holding(null, source(0, "Untitled source")) });
    const fetch = vi
      .spyOn(api, "pageFetch")
      .mockRejectedValueOnce({ kind: "invalid", message: "There is no page at this address." })
      .mockResolvedValueOnce(holding("C:/a/1/Focus.page", source(0, "Focus")));
    const discard = vi.spyOn(api, "pageDiscard").mockResolvedValue();
    useDraft.setState({ text: " https://example.org/gone " });
    render(<AddSourceView />);
    expect(fetch).not.toHaveBeenCalled();
    fireEvent.click(add("Get the page instead"));
    expect((await screen.findByRole("alert")).textContent).toContain("There is no page at this address.");
    expect(useDraft.getState().text).toBe("");

    act(() => addAddress("https://example.org/gone"));
    await screen.findByText("Article, 100 words");
    fireEvent.click(add("Remove https://example.org/gone"));
    expect(discard).toHaveBeenCalledWith("C:/a/1/Focus.page");
    expect(useDraft.getState().files).toEqual([]);
  });
});

it("takes a text for an address only when it is nothing else", () => {
  expect(asAddress(" https://example.org/a?b=1\n")).toBe("https://example.org/a?b=1");
  for (const text of [
    "",
    "example.org",
    "https://",
    "file:///C:/a",
    "See https://example.org",
    "https://a.b c",
  ])
    expect(asAddress(text)).toBeNull();
});
