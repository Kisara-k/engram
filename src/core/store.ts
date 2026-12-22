// Application state shared by the shell and the features: the open vault, the note list,
// which view and note are showing, and transient messages.
import { create } from "zustand";
import { api, errorMessage, type AppInfo, type Listing } from "./api";

export type View = "assistant" | "notes" | "graph" | "ingest" | "review" | "health" | "history";
export interface Toast {
  id: number;
  text: string;
  tone: "info" | "ok" | "error";
}

interface Store {
  info: AppInfo | null;
  booted: boolean;
  listing: Listing;
  /** Bumped whenever the vault's content changed; views refetch what they show. */
  revision: number;
  /** Paths reported changed on disk by another program, with the revision that reported them. */
  external: { paths: string[]; full: boolean; revision: number };
  view: View;
  /** The request whose review the review view shows. */
  reviewId: number | null;
  /** History requests the history view is narrowed to; null shows everything. */
  historyOnly: number[] | null;
  current: string | null;
  trail: string[];
  paletteOpen: boolean;
  settingsOpen: boolean;
  /** Tag the note list is narrowed to. */
  tagFilter: string | null;
  toasts: Toast[];
  /** Set by the open note: writes pending edits to disk before an action that needs them there. */
  flush: (() => Promise<void>) | null;
  /** Set by the open note: adds a link line to its text. */
  insertLink: ((name: string, reason?: string) => void) | null;

  boot: () => Promise<void>;
  setInfo: (info: AppInfo) => void;
  refresh: () => Promise<void>;
  externalChange: (paths: string[], full: boolean) => Promise<void>;
  go: (view: View) => void;
  openReview: (id: number) => void;
  showChanges: (historyIds: number[]) => void;
  open: (path: string) => void;
  openTarget: (target: string, from: string) => Promise<void>;
  back: () => void;
  createNote: (folder: string, name: string, template?: string) => Promise<string | null>;
  toast: (text: string, tone?: Toast["tone"]) => void;
  fail: (e: unknown) => void;
  dismiss: (id: number) => void;
  set: (patch: Partial<Store>) => void;
}

const EMPTY: Listing = { notes: [], folders: [], tags: [], files: [] };
let toastId = 1;

export const useStore = create<Store>((set, get) => ({
  info: null,
  booted: false,
  listing: EMPTY,
  revision: 0,
  external: { paths: [], full: false, revision: 0 },
  view: "assistant",
  reviewId: null,
  historyOnly: null,
  current: null,
  trail: [],
  paletteOpen: false,
  settingsOpen: false,
  tagFilter: null,
  toasts: [],
  flush: null,
  insertLink: null,

  boot: async () => {
    try {
      get().setInfo(await api.start());
    } catch (e) {
      get().fail(e);
    }
    set({ booted: true });
  },

  setInfo: (info) => {
    const before = get().info?.vault?.root;
    set({ info });
    if (info.vault?.root !== before) {
      set({
        current: null,
        trail: [],
        view: "assistant",
        reviewId: null,
        historyOnly: null,
        listing: EMPTY,
      });
      if (info.vault) void get().refresh();
    }
  },

  refresh: async () => {
    if (!get().info?.vault) return;
    try {
      const listing = await api.list();
      const current = get().current;
      const gone = current !== null && !listing.notes.some((n) => n.path === current);
      set((s) => ({ listing, revision: s.revision + 1, current: gone ? null : s.current }));
      if (get().current === null) {
        const welcome = listing.notes.find((n) => n.path === "Welcome.md") ?? listing.notes[0];
        if (welcome && !gone) set({ current: welcome.path });
      }
    } catch (e) {
      get().fail(e);
    }
  },

  externalChange: async (paths, full) => {
    await get().refresh();
    set((s) => ({ external: { paths, full, revision: s.revision } }));
  },

  go: (view) => set({ view, historyOnly: null }),
  openReview: (id) => set({ view: "review", reviewId: id }),
  showChanges: (historyIds) => set({ view: "history", historyOnly: historyIds }),

  open: (path) => {
    const { current, trail } = get();
    if (current === path) return set({ view: "notes" });
    set({ current: path, view: "notes", trail: current ? [...trail.slice(-30), current] : trail });
  },

  openTarget: async (target, from) => {
    try {
      const path = await api.resolve(target, from);
      if (path) return get().open(path);
      // A link to a note that does not exist yet creates it, as in Obsidian.
      const name = target.split("/").pop() ?? target;
      const folder = get().listing.folders.includes("Inbox") ? "Inbox" : "";
      await get().createNote(folder, name);
    } catch (e) {
      get().fail(e);
    }
  },

  back: () => {
    const trail = [...get().trail];
    const notes = get().listing.notes;
    let previous = trail.pop();
    while (previous && !notes.some((n) => n.path === previous)) previous = trail.pop();
    if (previous) set({ current: previous, trail, view: "notes" });
  },

  createNote: async (folder, name, template) => {
    try {
      const path = await api.create(folder, name, { template });
      await get().refresh();
      get().open(path);
      return path;
    } catch (e) {
      get().fail(e);
      return null;
    }
  },

  toast: (text, tone = "info") => {
    const id = toastId++;
    set((s) => ({ toasts: [...s.toasts.slice(-3), { id, text, tone }] }));
    window.setTimeout(() => get().dismiss(id), tone === "error" ? 9000 : 4200);
  },
  fail: (e) => get().toast(errorMessage(e), "error"),
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
  set: (patch) => set(patch),
}));

/** Colour role of a note type, as a CSS variable. */
export function kindColor(kind: string): string {
  switch (kind) {
    case "idea":
      return "var(--kind-idea)";
    case "source":
    case "source-text":
      return "var(--kind-source)";
    case "concept":
      return "var(--kind-concept)";
    case "journal":
      return "var(--kind-journal)";
    case "missing":
      return "var(--kind-missing)";
    default:
      return "var(--kind-note)";
  }
}

export const KIND_LABEL: Record<string, string> = {
  idea: "Idea",
  source: "Source",
  "source-text": "Source text",
  concept: "Concept",
  journal: "Journal",
  note: "Note",
  missing: "Not created yet",
};
