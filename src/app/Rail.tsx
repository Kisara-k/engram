// The one navigation: the parts of the second brain. Below 1100px it shows icons only.
import {
  BookOpen,
  BookPlus,
  Frame,
  Hash,
  HeartPulse,
  History,
  House,
  Lightbulb,
  MessagesSquare,
  Network,
  NotebookText,
  Settings,
  ListChecks,
  Scale,
  Shapes,
} from "lucide-react";
import type { ReactNode } from "react";
import { pluralOf, useOwnKinds } from "../core/kinds";
import { kindAt, type Place, useStore } from "../core/store";

interface Entry {
  label: string;
  icon: ReactNode;
  place: Place;
}

const MAIN: Entry[] = [
  { label: "Home", icon: <House aria-hidden />, place: { at: "home" } },
  { label: "Assistant", icon: <MessagesSquare aria-hidden />, place: { at: "assistant" } },
  { label: "Sources", icon: <BookOpen aria-hidden />, place: { at: "collection", kind: "source" } },
  { label: "Ideas", icon: <Lightbulb aria-hidden />, place: { at: "collection", kind: "idea" } },
  { label: "Topics", icon: <Hash aria-hidden />, place: { at: "topics" } },
  { label: "Action steps", icon: <ListChecks aria-hidden />, place: { at: "actions" } },
  { label: "Decisions", icon: <Scale aria-hidden />, place: { at: "decisions" } },
  { label: "Notes", icon: <NotebookText aria-hidden />, place: { at: "collection", kind: "note" } },
  { label: "Boards", icon: <Frame aria-hidden />, place: { at: "collection", kind: "board" } },
  { label: "Graph", icon: <Network aria-hidden />, place: { at: "graph" } },
];
const APART: Entry[] = [
  { label: "History", icon: <History aria-hidden />, place: { at: "history" } },
  { label: "Health", icon: <HeartPulse aria-hidden />, place: { at: "health" } },
];

/** The entry a place belongs to. Concepts and questions have none. `own` are the owner's kinds. */
export function railEntry(place: Place, kindOf: (path: string) => string, own: string[] = []): string | null {
  switch (place.at) {
    case "collection":
      return pluralOf(place.kind);
    case "topic":
    case "topics":
      return "Topics";
    case "disagreements":
      return "Ideas";
    case "review":
      return "Assistant";
    case "add_source":
      return "Add a source";
    case "item": {
      const kinds: Record<string, string> = {
        source: "Sources",
        "source-text": "Sources",
        idea: "Ideas",
        note: "Notes",
        journal: "Notes",
        board: "Boards",
      };
      const kind = kindOf(place.path);
      return kinds[kind] ?? (own.includes(kind) ? pluralOf(kind) : null);
    }
    default:
      return [...MAIN, ...APART].find((e) => e.place.at === place.at)?.label ?? null;
  }
}

export function Rail() {
  const own = useOwnKinds().map((k) => k.name);
  const current = useStore((s) => railEntry(s.place, (path) => kindAt(s.listing, path), own));
  // The owner's kinds stand after the ideas.
  const at = MAIN.findIndex((e) => e.label === "Ideas") + 1;
  const main: Entry[] = [
    ...MAIN.slice(0, at),
    ...own.map((kind) => ({
      label: pluralOf(kind),
      icon: <Shapes aria-hidden />,
      place: { at: "collection", kind } as const,
    })),
    ...MAIN.slice(at),
  ];
  // Icons alone need their name on hover.
  const narrow = useStore((s) => s.narrow);
  const { go, set } = useStore.getState();

  const row = (label: string, icon: ReactNode, on: boolean, run: () => void, className = "rail-row") => (
    <button
      key={label}
      type="button"
      className={className}
      title={narrow ? label : undefined}
      aria-label={label}
      aria-current={on ? "page" : undefined}
      onClick={run}
    >
      {icon}
      <span className="rail-label">{label}</span>
    </button>
  );
  const entry = (e: Entry) => row(e.label, e.icon, current === e.label, () => void go(e.place));

  return (
    <nav className="rail card flush" aria-label="Second brain">
      {row(
        "Add a source",
        <BookPlus aria-hidden />,
        current === "Add a source",
        () => void go({ at: "add_source" }),
        "btn rail-add",
      )}
      <div className="rail-group">{main.map(entry)}</div>
      <div className="rail-group rail-apart">
        {APART.map(entry)}
        {/* A dialog over the current place, not a place: never "current". */}
        {row("Settings", <Settings aria-hidden />, false, () => set({ settingsOpen: true }))}
      </div>
    </nav>
  );
}
