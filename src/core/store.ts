// Application state shared by the shell and the features: the second brain, the place the main area
// shows with the way back, the peek and panels, the editable surfaces and transient messages.
import { create } from "zustand";
import { api, errorMessage, type AppInfo, type Listing } from "./api";
import type { Kind } from "./api/knowledge";

/** What the main area shows. */
export type Place =
  | { at: "home" | "assistant" | "topics" | "history" | "health" | "add_source" }
  | { at: "collection"; kind: Kind }
  /** The graph; with `around`, only what is near that item. */
  | { at: "graph"; around?: string }
  /** What contradicts each other; the pairs of `path` first. */
  | { at: "disagreements"; path?: string }
  /** Action steps and evidence, of everything or of one topic. */
  | { at: "actions"; topic?: string }
  /** What the second brain says about a topic or a question. */
  | { at: "briefing"; topic?: string; question?: string }
  | { at: "topic"; topic: string }
  /** Decisions; one of them by its note, or a new one about `question`. */
  | { at: "decisions"; path?: string; question?: string }
  | { at: "review"; id: number }
  | { at: "item"; path: string; anchor?: string };

/** An editable view of one file: a page, the peek or a board. */
export interface Surface {
  id: symbol;
  path: string;
  /** Writes pending edits to disk. Rejects when something could not be written. */
  flush: () => Promise<void>;
  /** Takes a version of the same file that another surface saved. */
  apply?: (content: string, hash: string) => void;
  focus?: () => void;
}

export interface Panels {
  rail: boolean;
  right: boolean;
}

export interface Toast {
  id: number;
  text: string;
  tone: "info" | "ok" | "error";
  /** One thing to do about it, such as taking it back; such a message stays longer. */
  action?: { label: string; run: () => void };
}

interface Store {
  info: AppInfo | null;
  booted: boolean;
  listing: Listing;
  /** Bumped whenever the second brain's content changed; views refetch what they show. */
  revision: number;
  /** Paths reported changed on disk by another program, with the revision that reported them. */
  external: { paths: string[]; full: boolean; revision: number };
  place: Place;
  /** The places before this one, oldest first. */
  trail: Place[];
  /** A note shown over the view. Boards are never peeked. */
  peek: { path: string } | null;
  panels: Panels;
  /** The window is below 1100px: the right panel starts closed and lies over the content. */
  narrow: boolean;
  /** History requests the history view is narrowed to; null shows everything. */
  historyOnly: number[] | null;
  paletteOpen: boolean;
  settingsOpen: boolean;
  newNoteOpen: boolean;
  toasts: Toast[];
  /** Items opened lately, the latest first. */
  recent: string[];
  /** Words handed to the Assistant's input, which takes them when it is shown. */
  handed: string | null;
  surfaces: Map<symbol, Surface>;

  boot: () => Promise<void>;
  setInfo: (info: AppInfo) => void;
  refresh: () => Promise<void>;
  externalChange: (paths: string[], full: boolean) => Promise<void>;

  /** Writes pending edits, then shows the place. Stays where it is when an edit cannot be written. */
  go: (place: Place) => Promise<void>;
  open: (path: string, opts?: { anchor?: string }) => Promise<void>;
  openPeek: (path: string) => Promise<void>;
  closePeek: () => Promise<void>;
  back: () => Promise<void>;
  currentPath: () => string | null;
  openReview: (id: number) => Promise<void>;
  /** Opens the Assistant with `text` in its input. */
  ask: (text: string) => Promise<void>;
  showChanges: (historyIds: number[]) => Promise<void>;
  openTarget: (target: string, from: string) => Promise<void>;
  openJournal: () => Promise<void>;
  createNote: (name: string) => Promise<string | null>;
  /** A file was renamed or moved: every place that names it follows. */
  moved: (from: string, to: string) => void;
  togglePanel: (which: keyof Panels) => void;
  setNarrow: (narrow: boolean) => void;

  register: (surface: Surface) => () => void;
  flushAll: () => Promise<void>;
  flushPath: (path: string) => Promise<void>;
  saved: (path: string, content: string, hash: string, from: symbol) => void;

  toast: (text: string, tone?: Toast["tone"], action?: Toast["action"]) => void;
  fail: (e: unknown) => void;
  dismiss: (id: number) => void;
  set: (patch: Partial<Store>) => void;
}

/** New notes are written here; nothing asks where to file. */
export const NOTES_FOLDER = "Notes";

const EMPTY: Listing = { notes: [], folders: [], tags: [], files: [] };
const PANELS_KEY = "engram.panels";
const RECENT_KEY = "engram.recent";
let toastId = 1;
/** Only the latest navigation takes effect when several are waiting on a save. */
let navigation = 0;

function storedPanels(): Panels {
  try {
    const stored = JSON.parse(globalThis.localStorage?.getItem(PANELS_KEY) ?? "{}") as Partial<Panels>;
    return { rail: stored.rail !== false, right: stored.right !== false };
  } catch {
    return { rail: true, right: true };
  }
}

function storedRecent(): string[] {
  try {
    const stored: unknown = JSON.parse(globalThis.localStorage?.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(stored) ? stored.filter((p) => typeof p === "string") : [];
  } catch {
    return [];
  }
}

const samePlace = (a: Place, b: Place) =>
  a.at === b.at &&
  (a.at !== "collection" || a.kind === (b as typeof a).kind) &&
  (a.at !== "topic" || a.topic === (b as typeof a).topic) &&
  (a.at !== "review" || a.id === (b as typeof a).id) &&
  (a.at !== "briefing" || (a.topic === (b as typeof a).topic && a.question === (b as typeof a).question)) &&
  (a.at !== "disagreements" || a.path === (b as typeof a).path) &&
  (a.at !== "graph" || a.around === (b as typeof a).around) &&
  (a.at !== "decisions" || (a.path === (b as typeof a).path && a.question === (b as typeof a).question)) &&
  (a.at !== "item" || a.path === (b as typeof a).path);

/** The file most recently on screen: the current one, else the last one stepped away from. */
export function lastItem(s: { place: Place; trail: Place[] }): string | null {
  for (const place of [s.place, ...[...s.trail].reverse()]) if (place.at === "item") return place.path;
  return null;
}

export const isBoard = (path: string) => path.toLowerCase().endsWith(".canvas");

const exists = (listing: Listing, path: string) =>
  listing.notes.some((n) => n.path === path) || listing.files.some((f) => f.path === path);

export const useStore = create<Store>((set, get) => {
  /** Flushes, and says so when something could not be written. */
  const written = async (work: () => Promise<void>) => {
    try {
      await work();
      return true;
    } catch (e) {
      get().fail(e);
      return false;
    }
  };

  const seen = (path: string) => {
    const recent = [path, ...get().recent.filter((p) => p !== path)].slice(0, 20);
    globalThis.localStorage?.setItem(RECENT_KEY, JSON.stringify(recent));
    set({ recent });
  };

  return {
    info: null,
    booted: false,
    listing: EMPTY,
    revision: 0,
    external: { paths: [], full: false, revision: 0 },
    place: { at: "home" },
    trail: [],
    peek: null,
    panels: storedPanels(),
    narrow: false,
    historyOnly: null,
    paletteOpen: false,
    settingsOpen: false,
    newNoteOpen: false,
    toasts: [],
    handed: null,
    recent: storedRecent(),
    surfaces: new Map(),

    boot: async () => {
      try {
        get().setInfo(await api.start());
      } catch (e) {
        get().fail(e);
      }
      set({ booted: true });
    },

    setInfo: (info) => {
      const before = get().info?.brain?.root;
      set({ info });
      if (info.brain?.root !== before) {
        set({ place: { at: "home" }, trail: [], peek: null, historyOnly: null, listing: EMPTY });
        if (info.brain) void get().refresh();
      }
    },

    refresh: async () => {
      if (!get().info?.brain) return;
      try {
        const listing = await api.list();
        set((s) => ({ listing, revision: s.revision + 1 }));
      } catch (e) {
        get().fail(e);
      }
    },

    externalChange: async (paths, full) => {
      await get().refresh();
      set((s) => ({ external: { paths, full, revision: s.revision } }));
    },

    go: async (place) => {
      const ticket = ++navigation;
      if (!(await written(get().flushAll)) || ticket !== navigation) return;
      const { place: from, trail } = get();
      if (place.at === "item") seen(place.path);
      set({
        place,
        trail: samePlace(from, place) ? trail : [...trail.slice(-30), from],
        peek: null,
        historyOnly: null,
      });
    },

    open: (path, opts) => get().go({ at: "item", path, anchor: opts?.anchor }),

    openPeek: async (path) => {
      if (isBoard(path)) return get().open(path);
      if (!(await written(get().flushAll))) return;
      if (get().currentPath() === path) {
        set({ peek: null });
        for (const surface of get().surfaces.values()) if (surface.path === path) surface.focus?.();
        return;
      }
      seen(path);
      set({ peek: { path } });
    },

    closePeek: async () => {
      const { peek, flushPath } = get();
      if (peek && (await written(() => flushPath(peek.path)))) set({ peek: null });
    },

    back: async () => {
      const ticket = ++navigation;
      if (!(await written(get().flushAll)) || ticket !== navigation) return;
      const { listing } = get();
      const trail = [...get().trail];
      let previous = trail.pop();
      while (previous?.at === "item" && !exists(listing, previous.path)) previous = trail.pop();
      if (previous) set({ place: previous, trail, peek: null, historyOnly: null });
    },

    currentPath: () => {
      const { place } = get();
      return place.at === "item" ? place.path : null;
    },

    openReview: (id) => get().go({ at: "review", id }),

    ask: (text) => {
      set({ handed: text });
      return get().go({ at: "assistant" });
    },

    showChanges: async (historyIds) => {
      await get().go({ at: "history" });
      if (get().place.at === "history") set({ historyOnly: historyIds });
    },

    openTarget: async (target, from) => {
      try {
        // `Note#Heading` or `#^block`: the place inside is kept for the page to scroll to.
        const [name, ...rest] = target.split("#");
        const anchor = rest.join("#") || undefined;
        // Notes are resolved by the index; a board is a file of the listing.
        if (isBoard(name)) {
          const wanted = name
            .replace(/\\/g, "/")
            .replace(/^(\.?\/)+/, "")
            .toLowerCase();
          const board = get().listing.files.find((f) => {
            const path = f.path.toLowerCase();
            return path === wanted || path.endsWith(`/${wanted}`);
          });
          if (board) return await get().open(board.path);
          return get().toast(`There is no board "${name}".`, "error");
        }
        const path = name ? await api.resolve(name, from) : from;
        if (path) return await get().open(path, { anchor });
        // A link to a note that does not exist yet creates it, as in Obsidian.
        await get().createNote(name.split("/").pop() ?? name);
      } catch (e) {
        get().fail(e);
      }
    },

    openJournal: async () => {
      try {
        const path = await api.daily();
        await get().refresh();
        await get().open(path);
      } catch (e) {
        get().fail(e);
      }
    },

    createNote: async (name) => {
      try {
        const path = await api.create(NOTES_FOLDER, name);
        await get().refresh();
        await get().open(path);
        return path;
      } catch (e) {
        get().fail(e);
        return null;
      }
    },

    moved: (from, to) => {
      const follow = (place: Place): Place =>
        (place.at === "item" || place.at === "decisions") && place.path === from
          ? { ...place, path: to }
          : place;
      set((s) => ({
        place: follow(s.place),
        trail: s.trail.map(follow),
        peek: s.peek?.path === from ? { path: to } : s.peek,
        recent: s.recent.map((p) => (p === from ? to : p)),
      }));
    },

    togglePanel: (which) => {
      const { panels, narrow } = get();
      const next = { ...panels, [which]: !panels[which] };
      set({ panels: next });
      // Below 1100px the right panel is opened for a moment; the preference is the wide window's.
      const kept = narrow ? { ...next, right: storedPanels().right } : next;
      globalThis.localStorage?.setItem(PANELS_KEY, JSON.stringify(kept));
    },

    setNarrow: (narrow) =>
      set((s) => ({ narrow, panels: { ...s.panels, right: narrow ? false : storedPanels().right } })),

    register: (surface) => {
      const add = new Map(get().surfaces).set(surface.id, surface);
      set({ surfaces: add });
      return () => {
        const rest = new Map(get().surfaces);
        rest.delete(surface.id);
        set({ surfaces: rest });
      };
    },

    flushAll: async () => {
      await Promise.all([...get().surfaces.values()].map((surface) => surface.flush()));
    },

    flushPath: async (path) => {
      const mine = [...get().surfaces.values()].filter((surface) => surface.path === path);
      await Promise.all(mine.map((surface) => surface.flush()));
    },

    saved: (path, content, hash, from) => {
      for (const surface of get().surfaces.values())
        if (surface.path === path && surface.id !== from) surface.apply?.(content, hash);
    },

    toast: (text, tone = "info", action) => {
      const id = toastId++;
      set((s) => ({ toasts: [...s.toasts.slice(-3), { id, text, tone, action }] }));
      window.setTimeout(() => get().dismiss(id), action ? 12000 : tone === "error" ? 9000 : 4200);
    },
    fail: (e) => get().toast(errorMessage(e), "error"),
    dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
    set: (patch) => set(patch),
  };
});

/** The kind of the item at a path, as far as the listing knows it. */
export function kindAt(listing: Listing, path: string): Kind | "source-text" {
  if (isBoard(path)) return "board";
  return (listing.notes.find((n) => n.path === path)?.kind ?? "note") as Kind | "source-text";
}

/** Colour role of a note type, as a CSS variable. */
export function kindColor(kind: string): string {
  switch (kind) {
    case "idea":
      return "var(--app-kind-idea)";
    case "source":
    case "source-text":
      return "var(--app-kind-source)";
    case "concept":
      return "var(--app-kind-concept)";
    case "question":
      return "var(--app-kind-question)";
    case "journal":
      return "var(--app-kind-journal)";
    case "board":
      return "var(--app-kind-board)";
    case "missing":
      return "var(--app-kind-missing)";
    default:
      return useStore.getState().info?.settings.kinds?.some((k) => k.name === kind)
        ? "var(--app-kind-own)"
        : "var(--app-kind-note)";
  }
}

export const KIND_LABEL: Record<string, string> = {
  idea: "Idea",
  source: "Source",
  "source-text": "Source text",
  concept: "Concept",
  question: "Question",
  journal: "Journal",
  board: "Board",
  note: "Note",
  missing: "Not created yet",
};

export const kindLabel = (kind: string) => KIND_LABEL[kind] ?? kind.charAt(0).toUpperCase() + kind.slice(1);
