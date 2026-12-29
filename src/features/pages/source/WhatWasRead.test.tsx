// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { api, type SourceRead } from "../../../core/api";
import { useStore } from "../../../core/store";
import { WhatWasRead } from "./WhatWasRead";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const section = (at: number, title: string, rest: Partial<SourceRead["sections"][number]>) => ({
  text: "Library/Book (text).md",
  at,
  title,
  words: 900,
  ideas: 0,
  found: null,
  error: null,
  ...rest,
});

it("says what each section gave when opened, and asks for more of one", async () => {
  const read = vi.spyOn(api, "sourceRead").mockResolvedValue({
    sections: [
      section(0, "One", { ideas: 2, found: 5 }),
      section(1, "Two", {}),
      section(2, "Three", { error: "The limit is reached.", found: 0 }),
    ],
    unplaced: 1,
  });
  const submit = vi.spyOn(api, "requestSubmit").mockResolvedValue({} as never);
  const go = vi.fn(async () => {});
  useStore.setState({ flushAll: async () => {}, go });
  render(<WhatWasRead source={{ path: "Sources/Book.md", name: "Book", kind: "source" }} />);
  expect(read).not.toHaveBeenCalled();
  const details = screen.getByText("What was read").closest("details")!;
  details.open = true;
  fireEvent(details, new Event("toggle"));

  await screen.findByText("2 of 5 ideas kept");
  expect(screen.getByText("No ideas")).toBeTruthy();
  expect(screen.getByText("Not fully read: The limit is reached.")).toBeTruthy();
  expect(screen.getByText("1 idea from this source names no passage.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Look deeper: Two" }));
  await waitFor(() => expect(go).toHaveBeenCalledWith({ at: "assistant" }));
  expect(submit.mock.calls[0][2]).toEqual({
    deeper: { source: "Sources/Book.md", text: "Library/Book (text).md", at: 1 },
  });
});
