// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, events, type SourceFile } from "../../core/api";
import { CaptureWindow } from "./CaptureWindow";

const tauri = vi.hoisted(() => ({
  drop: null as null | ((e: { payload: { type: string; paths: string[] } }) => void),
}));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (fn: typeof tauri.drop) => {
      tauri.drop = fn;
      return () => {};
    },
  }),
}));

const holding = (file: string | null, count = 1): SourceFile => ({
  file,
  error: null,
  sources: Array.from({ length: count }, (_, at) => ({
    at,
    title: "T",
    kind: "article",
    pictures: 0,
    sections: [{ title: "T", words: 9, parts: 1 }],
  })),
});
const box = () => screen.getByRole("textbox", { name: "What to keep" }) as HTMLTextAreaElement;
const type = (value: string) => fireEvent.change(box(), { target: { value } });
const press = (key: string, more = {}) => fireEvent.keyDown(box(), { key, ...more });

let shown = () => {};
let hide: ReturnType<typeof vi.spyOn>;
let journal: ReturnType<typeof vi.spyOn>;
let submit: ReturnType<typeof vi.spyOn>;
let clipboard: string | null;
beforeEach(() => {
  localStorage.clear();
  clipboard = null;
  vi.spyOn(events, "captureShown").mockImplementation(async (fn) => {
    shown = fn;
    return () => {};
  });
  vi.spyOn(api, "clipboardOffer").mockImplementation(async () => clipboard);
  hide = vi.spyOn(api, "captureHide").mockResolvedValue();
  journal = vi.spyOn(api, "journalAdd").mockResolvedValue("Journal/x.md");
  submit = vi.spyOn(api, "requestSubmit").mockResolvedValue({} as never);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("capture", () => {
  it("adds to the journal with Enter, says so and goes", async () => {
    render(<CaptureWindow />);
    type("A thought");
    press("Enter", { shiftKey: true });
    expect(journal).not.toHaveBeenCalled();
    press("Enter");
    expect(await screen.findByText("Added to today's journal.")).toBeTruthy();
    expect(journal).toHaveBeenCalledWith("A thought");
    expect(box().value).toBe("");
    await waitFor(() => expect(hide).toHaveBeenCalled(), { timeout: 2500 });
  });

  it("keeps what is typed when it is closed or could not be saved", async () => {
    journal.mockRejectedValue({ kind: "io", message: "The disk is full." });
    const first = render(<CaptureWindow />);
    type("Half a thought");
    press("Escape");
    expect(hide).toHaveBeenCalledTimes(1);
    expect(box().value).toBe("Half a thought");
    press("Enter");
    expect((await screen.findByRole("alert")).textContent).toBe("The disk is full.");
    first.unmount();
    render(<CaptureWindow />);
    expect(box().value).toBe("Half a thought");
  });

  it("offers the clipboard and takes it only on a click", async () => {
    render(<CaptureWindow />);
    type("Read this");
    clipboard = "https://example.org/a";
    act(() => shown());
    const offer = await screen.findByRole("button", { name: /Use the copied address/ });
    expect(box().value).toBe("Read this");
    fireEvent.click(offer);
    expect(box().value).toBe("Read this\nhttps://example.org/a");
    expect(screen.queryByRole("button", { name: /Use the copied/ })).toBeNull();
  });

  it("adds a text as a source with Ctrl+Enter", async () => {
    vi.spyOn(api, "sourcePreview").mockResolvedValue([holding(null)]);
    vi.spyOn(api, "attachText").mockResolvedValue("C:/attachments/1/Text.md");
    const fetch = vi.spyOn(api, "pageFetch");
    render(<CaptureWindow />);
    type("A long text with https://example.org in it");
    press("Enter", { ctrlKey: true });
    expect(await screen.findByText("Added as a source.")).toBeTruthy();
    expect(submit.mock.calls[0].slice(1)).toEqual([
      ["C:/attachments/1/Text.md"],
      { sources: [{ file: "C:/attachments/1/Text.md", at: 0 }] },
    ]);
    expect(fetch).not.toHaveBeenCalled();
    expect(journal).not.toHaveBeenCalled();
  });

  it("opens an address and forgets the page when it cannot be added", async () => {
    vi.spyOn(api, "pageFetch").mockResolvedValue(holding("C:/attachments/2/P.page"));
    const discard = vi.spyOn(api, "pageDiscard").mockResolvedValue();
    submit.mockRejectedValue({ kind: "ai", message: "No model is chosen." });
    render(<CaptureWindow />);
    type("https://example.org/a");
    press("Enter", { ctrlKey: true });
    expect((await screen.findByRole("alert")).textContent).toBe("No model is chosen.");
    expect(discard).toHaveBeenCalledWith("C:/attachments/2/P.page");
    expect(box().value).toBe("https://example.org/a");
  });

  it("takes dropped files as sources only", async () => {
    const preview = vi.spyOn(api, "sourcePreview").mockImplementation(async ([f]) => [holding(f, 12)]);
    render(<CaptureWindow />);
    await waitFor(() => expect(tauri.drop).toBeTruthy());
    act(() => tauri.drop!({ payload: { type: "drop", paths: ["C:\\a.json"] } }));
    expect(screen.getByText("a.json")).toBeTruthy();
    press("Enter");
    expect((await screen.findByRole("alert")).textContent).toContain("only be added as a source");
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("12 conversations"));
    expect(submit).not.toHaveBeenCalled();
    preview.mockImplementation(async ([f]) => [holding(f, 2)]);
    press("Enter", { ctrlKey: true });
    expect(await screen.findByText("Added 2 sources.")).toBeTruthy();
  });
});
