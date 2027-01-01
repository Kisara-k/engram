// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, events, type Leaving as Way } from "../core/api";
import { useStore } from "../core/store";
import { initialDraft, useDraft } from "../features/ingest/draft";
import { keysOf } from "../features/settings/keys";
import { HandedOver } from "./HandedOver";
import { Leaving } from "./Leaving";
import { currentToasts } from "../theme-kit/ui/toast";

const initial = useStore.getState();
let ask: (way: Way) => void;
let go: ReturnType<typeof vi.spyOn>;
let stay: ReturnType<typeof vi.spyOn>;
let flushAll: ReturnType<typeof vi.fn<() => Promise<void>>>;
beforeEach(() => {
  flushAll = vi.fn(async () => {});
  useStore.setState({ ...initial, flushAll, setInfo: () => {} }, true);
  vi.spyOn(events, "leaving").mockImplementation(async (fn) => {
    ask = (way) => act(() => fn(way));
    return () => {};
  });
  vi.spyOn(api, "leaveHeard").mockResolvedValue();
  go = vi.spyOn(api, "leaveGo").mockResolvedValue();
  stay = vi.spyOn(api, "leaveStay").mockResolvedValue();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("leaving", () => {
  it("writes what is typed before it goes", async () => {
    let written = () => {};
    flushAll.mockReturnValue(new Promise((done) => (written = done)));
    render(<Leaving />);
    ask("quit");
    expect(api.leaveHeard).toHaveBeenCalled();
    expect(go).not.toHaveBeenCalled();
    written();
    await waitFor(() => expect(go).toHaveBeenCalledWith(true));
  });

  it("stays when an edit cannot be written, and quits only on the owner's word", async () => {
    flushAll.mockRejectedValue(new Error("The disk is full."));
    render(<Leaving />);
    ask("quit");
    expect(await screen.findByText("The disk is full.")).toBeTruthy();
    expect(stay).toHaveBeenCalled();
    expect(go).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Quit anyway" }));
    await waitFor(() => expect(go).toHaveBeenCalledWith(true));
  });

  it("explains the first time and keeps the choice", async () => {
    const set = vi.spyOn(api, "settingsSet").mockResolvedValue({} as never);
    render(<Leaving />);
    ask("ask");
    expect(screen.getByRole("dialog", { name: "Keep Engram running?" })).toBeTruthy();
    expect(go).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Keep running" }));
    await waitFor(() => expect(go).toHaveBeenCalledWith(false));
    expect(set).toHaveBeenCalledWith({ keep_running: true });
    ask("ask");
    fireEvent.click(screen.getByRole("button", { name: "Quit Engram" }));
    await waitFor(() => expect(go).toHaveBeenLastCalledWith(true));
    expect(set).toHaveBeenLastCalledWith({ keep_running: false });
  });
});

it("puts handed files into Add a source and submits nothing", async () => {
  useDraft.setState(initialDraft);
  const place = vi.fn(async () => {});
  useStore.setState({ go: place });
  vi.spyOn(events, "sourceHanded").mockResolvedValue(() => {});
  vi.spyOn(api, "sourceHanded").mockResolvedValue({ files: ["C:\\a.pdf"], left_out: 1 });
  vi.spyOn(api, "sourcePreview").mockResolvedValue([]);
  const submit = vi.spyOn(api, "requestSubmit");
  render(<HandedOver />);
  await waitFor(() => expect(place).toHaveBeenCalledWith({ at: "add_source" }));
  expect(useDraft.getState().files.map((f) => f.path)).toEqual(["C:\\a.pdf"]);
  expect(currentToasts().at(-1)!.text).toBe("1 item was left out. Only files can be added.");
  expect(submit).not.toHaveBeenCalled();
});

it("writes a pressed shortcut as the settings do", () => {
  const none = { ctrlKey: false, altKey: false, shiftKey: false, metaKey: false };
  expect(keysOf({ ...none, code: "KeyE", ctrlKey: true, altKey: true })).toBe("Ctrl+Alt+E");
  expect(keysOf({ ...none, code: "F5", metaKey: true, shiftKey: true })).toBe("Shift+Win+F5");
  expect(keysOf({ ...none, code: "KeyE", shiftKey: true })).toBeNull();
  expect(keysOf({ ...none, code: "ControlLeft", ctrlKey: true })).toBeNull();
});
