// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type AppInfo, type Listing } from "./api";
import { lastItem, type Surface, useStore } from "./store";
import { currentToasts } from "../theme-kit/ui/toast";

const note = (path: string) => ({
  path,
  name: path,
  folder: "",
  kind: "note",
  mtime: 0,
  words: 0,
  tags: [],
  aliases: [],
  excerpt: "",
  item: true,
});
const LISTING: Listing = { notes: [note("A.md"), note("B.md")], folders: [], tags: [], files: [] };
const item = (path: string) => ({ at: "item" as const, path, anchor: undefined });

const surface = (path: string, over: Partial<Surface> = {}): Surface => ({
  id: Symbol(path),
  path,
  flush: vi.fn(() => Promise.resolve()),
  apply: vi.fn(),
  focus: vi.fn(),
  ...over,
});

const initial = useStore.getState();
beforeEach(() => {
  localStorage.clear();
  useStore.setState({ ...initial, listing: LISTING, surfaces: new Map() }, true);
});

describe("store: places", () => {
  it("shows a place and steps back through the trail", async () => {
    const s = useStore.getState();
    await s.open("A.md");
    await s.open("B.md");
    await s.go({ at: "topic", topic: "x" });
    expect(useStore.getState().trail).toEqual([{ at: "home" }, item("A.md"), item("B.md")]);
    expect(useStore.getState().currentPath()).toBeNull();
    expect(lastItem(useStore.getState())).toBe("B.md");
    await s.back();
    expect(useStore.getState().currentPath()).toBe("B.md");
    await s.back();
    await s.back();
    expect(useStore.getState().place).toEqual({ at: "home" });
    await s.back();
    expect(useStore.getState().place).toEqual({ at: "home" });
  });

  it("does not repeat a place and skips items that are gone", async () => {
    const s = useStore.getState();
    await s.open("Gone.md");
    await s.open("A.md");
    await s.open("A.md");
    expect(useStore.getState().trail).toHaveLength(2);
    await s.back();
    expect(useStore.getState().place).toEqual({ at: "home" });
  });

  it("follows a rename in the place, the trail and the peek", async () => {
    const s = useStore.getState();
    await s.open("A.md");
    await s.open("B.md");
    useStore.setState({ peek: { path: "A.md" } });
    s.moved("A.md", "C.md");
    expect(useStore.getState().trail).toContainEqual(item("C.md"));
    expect(useStore.getState().peek).toEqual({ path: "C.md" });
  });
});

describe("store: forward", () => {
  it("goes forward again, until a new place is gone to", async () => {
    const s = useStore.getState();
    await s.open("A.md");
    await s.open("B.md");
    await s.back();
    await s.back();
    expect(useStore.getState().ahead).toEqual([item("A.md"), item("B.md")]);
    await s.forward();
    expect(useStore.getState().currentPath()).toBe("A.md");
    expect(useStore.getState().trail).toEqual([{ at: "home" }]);
    await s.go({ at: "graph" });
    await s.forward();
    expect(useStore.getState().place).toEqual({ at: "graph" });
  });

  it("skips what is gone and does not stay at the same place", async () => {
    const s = useStore.getState();
    useStore.setState({ place: item("A.md"), trail: [{ at: "graph" }, item("A.md"), item("Gone.md")] });
    await s.back();
    expect(useStore.getState().place).toEqual({ at: "graph" });
    await s.forward();
    expect(useStore.getState().currentPath()).toBe("A.md");
  });
});

describe("store: the last place", () => {
  const info = (root: string) =>
    ({ brain: { root, notes: 2 }, settings: { kinds: [] } }) as unknown as AppInfo;
  /** Leaves at a place and starts again. */
  const restart = async (leave: () => Promise<void>, root = "C:\\B") => {
    vi.spyOn(api, "list").mockResolvedValue(LISTING);
    useStore.getState().setInfo(info("C:\\B"));
    await leave();
    useStore.setState({ ...initial, surfaces: new Map() }, true);
    useStore.getState().setInfo(info(root));
    await vi.waitFor(() => expect(useStore.getState().listing).toBe(LISTING));
  };
  afterEach(() => vi.restoreAllMocks());

  it("opens again after a restart, for the same second brain only", async () => {
    await restart(() => useStore.getState().open("B.md"));
    expect(useStore.getState().currentPath()).toBe("B.md");
    await restart(() => useStore.getState().open("B.md"), "D:\\Other");
    expect(useStore.getState().place).toEqual({ at: "home" });
  });

  it("falls back to Home when it is no longer there", async () => {
    await restart(() => useStore.getState().open("Gone.md"));
    await vi.waitFor(() => expect(useStore.getState().place).toEqual({ at: "home" }));
    vi.spyOn(api, "reviewGet").mockRejectedValue(new Error("gone"));
    await restart(() => useStore.getState().go({ at: "review", id: 9 }));
    await vi.waitFor(() => expect(useStore.getState().place).toEqual({ at: "home" }));
  });
});

describe("store: surfaces", () => {
  it("writes pending edits before going, and stays when that fails", async () => {
    const s = useStore.getState();
    const ok = surface("A.md");
    const unregister = s.register(ok);
    await s.go({ at: "graph" });
    expect(ok.flush).toHaveBeenCalled();
    unregister();
    s.register(surface("A.md", { flush: () => Promise.reject(new Error("Not saved.")) }));
    await s.go({ at: "history" });
    await s.back();
    expect(useStore.getState().place).toEqual({ at: "graph" });
    expect(currentToasts().at(-1)!.text).toBe("Not saved.");
  });

  it("flushes one path only", async () => {
    const [a, b] = [surface("A.md"), surface("B.md")];
    useStore.getState().register(a);
    useStore.getState().register(b);
    await useStore.getState().flushPath("A.md");
    expect(a.flush).toHaveBeenCalled();
    expect(b.flush).not.toHaveBeenCalled();
  });

  it("gives a saved version to the other surfaces of the same file", () => {
    const [mine, twin, other] = [surface("A.md"), surface("A.md"), surface("B.md")];
    for (const one of [mine, twin, other]) useStore.getState().register(one);
    useStore.getState().saved("A.md", "text", "h2", mine.id);
    expect(twin.apply).toHaveBeenCalledWith("text", "h2");
    expect(mine.apply).not.toHaveBeenCalled();
    expect(other.apply).not.toHaveBeenCalled();
  });
});

describe("store: peek and panels", () => {
  it("peeks a note, and focuses the page when the note is already shown", async () => {
    const s = useStore.getState();
    await s.open("A.md");
    await s.openPeek("B.md");
    expect(useStore.getState().peek).toEqual({ path: "B.md" });
    const page = surface("A.md");
    s.register(page);
    await s.openPeek("A.md");
    expect(useStore.getState().peek).toBeNull();
    expect(page.focus).toHaveBeenCalled();
  });

  it("opens a board as a place instead of peeking it", async () => {
    await useStore.getState().openPeek("Map.canvas");
    expect(useStore.getState().currentPath()).toBe("Map.canvas");
    expect(useStore.getState().peek).toBeNull();
  });

  it("closes the peek when the view changes", async () => {
    await useStore.getState().openPeek("B.md");
    await useStore.getState().go({ at: "graph" });
    expect(useStore.getState().peek).toBeNull();
  });

  it("keeps the panel switches, and leaves the right one closed in a narrow window", () => {
    const s = useStore.getState();
    s.togglePanel("rail");
    expect(JSON.parse(localStorage.getItem("engram.panels")!)).toEqual({ rail: false, right: true });
    s.setNarrow(true);
    expect(useStore.getState().panels.right).toBe(false);
    s.togglePanel("right");
    expect(useStore.getState().panels.right).toBe(true);
    s.setNarrow(true);
    s.setNarrow(false);
    expect(useStore.getState().panels).toEqual({ rail: false, right: true });
  });

  it("keeps today's journal entry one step away", async () => {
    vi.spyOn(api, "daily").mockResolvedValue("Journal/2026-12-22.md");
    vi.spyOn(api, "list").mockResolvedValue(LISTING);
    useStore.setState({ info: { brain: { root: "C:\\b", notes: 2 } } as never });
    await useStore.getState().openJournal();
    expect(useStore.getState().currentPath()).toBe("Journal/2026-12-22.md");
  });
});
