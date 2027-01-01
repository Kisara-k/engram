// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type NoteDoc, type Recall } from "../../core/api";
import { useStore } from "../../core/store";
import { KeepInMind } from "./KeepInMind";
import { RememberCard } from "./RememberCard";
import { currentToasts } from "../../theme-kit/ui/toast";

const recall = (name: string, question = `What does ${name} change?`): Recall => ({
  question,
  ideas: [
    {
      item: { path: `Ideas/${name}.md`, name, kind: "idea" },
      text: `The text of ${name}.`,
      source: { path: "Sources/Book.md", name: "Book", kind: "source" },
      passage: { path: "Library/Book (text).md", anchor: "^p3", label: "p. 4" },
    },
  ],
});

const doc = (kept: boolean) =>
  ({
    meta: { path: "Ideas/A.md" },
    content: "text",
    hash: "1",
    properties: kept
      ? [{ key: "keep_in_mind", value: { type: "checkbox", value: true }, editable: true }]
      : [],
  }) as unknown as NoteDoc;

const open = vi.fn(async () => {});

beforeEach(() => {
  useStore.setState({ open, refresh: async () => {}, flushPath: async () => {}, saved: vi.fn() });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  open.mockClear();
});

describe("remember", () => {
  it("asks, shows the idea with its passage and takes the answer, by keys", async () => {
    vi.spyOn(api, "rememberNext").mockResolvedValue(recall("A"));
    const answer = vi.spyOn(api, "rememberAnswer").mockResolvedValueOnce(recall("B")).mockResolvedValue(null);
    render(<RememberCard />);
    await screen.findByText("What does A change?");
    await screen.findByRole("textbox", { name: "Your answer" });
    // The idea stays hidden, and an answer does not count, before it is shown.
    fireEvent.keyDown(document.body, { key: "1" });
    expect(answer).not.toHaveBeenCalled();
    expect(screen.queryByText("The text of A.")).toBeNull();

    fireEvent.keyDown(document.body, { key: " " });
    expect(screen.getByText("The text of A.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "p. 4" }));
    expect(open).toHaveBeenCalledWith("Library/Book (text).md", { anchor: "^p3" });

    fireEvent.keyDown(document.body, { key: "1" });
    await screen.findByText("What does B change?");
    expect(answer).toHaveBeenCalledWith("Ideas/A.md", "had_it");
    expect(screen.queryByText("The text of B.")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Show" }));
    fireEvent.keyDown(document.body, { key: "2" });
    await waitFor(() => expect(screen.queryByRole("region", { name: "Keep in mind" })).toBeNull());
    expect(answer).toHaveBeenLastCalledWith("Ideas/B.md", "not_quite");
  });

  it("leaves keys typed elsewhere alone", async () => {
    vi.spyOn(api, "rememberNext").mockResolvedValue(recall("A"));
    render(
      <>
        <RememberCard />
        <input aria-label="Other" />
      </>,
    );
    await screen.findByText("What does A change?");
    await screen.findByRole("textbox", { name: "Your answer" });
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Other" }), { key: " " });
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Your answer" }), { key: " " });
    fireEvent.keyDown(document.body, { key: " ", ctrlKey: true });
    expect(screen.queryByText("The text of A.")).toBeNull();
  });

  it("draws nothing when there is nothing to ask", async () => {
    const next = vi.spyOn(api, "rememberNext").mockResolvedValue(null);
    const { container } = render(<RememberCard />);
    await waitFor(() => expect(next).toHaveBeenCalled());
    expect(container.innerHTML).toBe("");
  });

  it("replaces a bad question, and stops asking with a way back", async () => {
    vi.spyOn(api, "rememberNext").mockResolvedValue(recall("A"));
    const question = vi.spyOn(api, "rememberQuestion").mockResolvedValue(recall("A", "And now?"));
    const keep = vi.spyOn(api, "rememberKeep").mockResolvedValue(doc(false));
    render(<RememberCard />);
    await screen.findByText("What does A change?");
    await screen.findByRole("textbox", { name: "Your answer" });
    const menu = (item: string) => {
      fireEvent.click(screen.getByRole("button", { name: "More about this question" }));
      fireEvent.click(screen.getByRole("menuitem", { name: item }));
    };
    menu("Bad question, ask another");
    await screen.findByText("And now?");
    expect(question).toHaveBeenCalledWith("Ideas/A.md", null);

    menu("Write the question myself");
    fireEvent.change(screen.getByRole("textbox", { name: "Question" }), { target: { value: "Mine?" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(question).toHaveBeenLastCalledWith("Ideas/A.md", "Mine?"));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    menu("Stop asking");
    await waitFor(() => expect(currentToasts().at(-1)?.text).toMatch(/no longer asked about/));
    expect(keep).toHaveBeenCalledWith("Ideas/A.md", false);
    void currentToasts().at(-1)!.undo!();
    await waitFor(() => expect(keep).toHaveBeenLastCalledWith("Ideas/A.md", true));
  });

  it("keeps an idea in mind from its page, and lets it go", async () => {
    const keep = vi.spyOn(api, "rememberKeep").mockResolvedValue(doc(true));
    const { rerender } = render(<KeepInMind doc={doc(false)} />);
    const button = () => screen.getByRole("button", { name: "Keep in mind" });
    expect(button().getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(button());
    await waitFor(() => expect(currentToasts().at(-1)?.text).toMatch(/^Home will ask/));
    expect(keep).toHaveBeenCalledWith("Ideas/A.md", true);
    rerender(<KeepInMind doc={doc(true)} />);
    expect(button().getAttribute("aria-pressed")).toBe("true");
    await waitFor(() => expect((button() as HTMLButtonElement).disabled).toBe(false));
    fireEvent.click(button());
    await waitFor(() => expect(keep).toHaveBeenLastCalledWith("Ideas/A.md", false));
    expect(currentToasts().filter((t) => t.text.startsWith("Home will ask"))).toHaveLength(1);
  });
});
