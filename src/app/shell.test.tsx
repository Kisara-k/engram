// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type AppInfo } from "../core/api";
import { useStore } from "../core/store";
import { PromptDialog } from "../design/ui";
import { shortcut } from "./App";
import { insideBrain } from "./BoardView";
import { FirstRun } from "./FirstRun";
import { Rail, railEntry } from "./Rail";

const info = (over: Partial<AppInfo> = {}): AppInfo => ({
  settings: {
    location: null,
    appearance: { base_tint: "", accent: "", solid: false },
    agent_access: false,
    keep_running: null,
    notify_finished: true,
    capture_shortcut: "Ctrl+Alt+E",
    graph_groups: [],
    kinds: [],
    source_types: [],
  },
  ai_ready: false,
  brain: null,
  proposed_location: "C:\\Knowledge\\Second Brain",
  ...over,
});

const initial = useStore.getState();
beforeEach(() => useStore.setState(initial, true));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const press = (key: string, more: KeyboardEventInit = {}) =>
  shortcut(new KeyboardEvent("keydown", { key, ...more }));

describe("rail", () => {
  it("marks the current part and goes to another", async () => {
    render(<Rail />);
    expect(screen.getByRole("button", { name: "Home" }).getAttribute("aria-current")).toBe("page");
    fireEvent.click(screen.getByRole("button", { name: "Ideas" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Ideas" }).getAttribute("aria-current")).toBe("page"),
    );
  });

  it("knows which part an item belongs to", () => {
    const at = { at: "item", path: "x" } as const;
    expect(railEntry(at, () => "journal")).toBe("Notes");
    expect(railEntry(at, () => "board")).toBe("Boards");
    expect(railEntry(at, () => "concept")).toBeNull();
    expect(railEntry({ at: "review", id: 1 }, () => "")).toBe("Assistant");
  });
});

describe("first run", () => {
  it("sets the proposed location up", async () => {
    const setup = vi.spyOn(api, "brainSetup").mockResolvedValue(info());
    useStore.setState({ info: info() });
    render(<FirstRun />);
    fireEvent.click(screen.getByRole("button", { name: "Start" }));
    await waitFor(() => expect(setup).toHaveBeenCalledWith("C:\\Knowledge\\Second Brain"));
  });

  it("shows why a folder could not be used", async () => {
    vi.spyOn(api, "brainSetup").mockRejectedValue({ kind: "io", message: "Access is denied." });
    useStore.setState({ info: info() });
    render(<FirstRun />);
    fireEvent.click(screen.getByRole("button", { name: "Start" }));
    expect((await screen.findByRole("alert")).textContent).toBe("Access is denied.");
  });

  it("names a location that is gone and offers a way on", () => {
    const gone = info();
    gone.settings.location = "D:\\Brain";
    useStore.setState({ info: gone });
    render(<FirstRun />);
    expect(screen.getByText("D:\\Brain")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Choose the folder again" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Start" })).toBeNull();
  });
});

describe("shortcuts", () => {
  it("does nothing until the second brain is open", () => {
    press("k", { ctrlKey: true });
    expect(useStore.getState().paletteOpen).toBe(false);
  });

  it("switches the panels and finds", () => {
    useStore.setState({ info: info({ brain: { root: "C:\\b", notes: 0 } }) });
    press("ArrowLeft", { ctrlKey: true, altKey: true });
    expect(useStore.getState().panels.rail).toBe(false);
    press("ArrowRight", { ctrlKey: true, altKey: true });
    expect(useStore.getState().panels.right).toBe(false);
    press("k", { ctrlKey: true });
    expect(useStore.getState().paletteOpen).toBe(true);
  });
});

describe("prompt dialog", () => {
  it("submits through its form, so the Enter that sends it goes no further", async () => {
    const submit = vi.fn();
    const close = vi.fn();
    render(<PromptDialog title="New board" label="Name" action="Create" onSubmit={submit} onClose={close} />);
    const field = screen.getByLabelText("Name");
    fireEvent.change(field, { target: { value: "Plan" } });
    fireEvent.submit(field.closest("form")!);
    await waitFor(() => expect(close).toHaveBeenCalled());
    expect(submit).toHaveBeenCalledWith("Plan");
  });
});

describe("board image", () => {
  it("takes a file inside the second brain only", () => {
    expect(insideBrain("C:\\B", "c:\\b\\Attachments\\a.png")).toBe("Attachments/a.png");
    expect(insideBrain("C:\\B", "C:\\Bother\\a.png")).toBeNull();
  });
});
