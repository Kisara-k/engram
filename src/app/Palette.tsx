// Find or ask (Ctrl+K): jump to a note or board by name, search note text, go somewhere, or create a note.
import { CalendarDays, CornerDownLeft, FilePlus2, Search, TextSearch } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { api, type SearchHit } from "../core/api";
import { type Place, useStore } from "../core/store";
import { fuzzyRank } from "../core/text";
import { Highlight, KindDot } from "../design/ui";

interface Item {
  key: string;
  icon: ReactNode;
  label: ReactNode;
  sub?: ReactNode;
  run: () => void | Promise<unknown>;
}

const PLACES: [Place, string][] = [
  [{ at: "home" }, "Go to Home"],
  [{ at: "assistant" }, "Ask or tell the Assistant"],
  [{ at: "collection", kind: "source" }, "Go to Sources"],
  [{ at: "collection", kind: "idea" }, "Go to Ideas"],
  [{ at: "topics" }, "Go to Topics"],
  [{ at: "collection", kind: "note" }, "Go to Notes"],
  [{ at: "collection", kind: "board" }, "Go to Boards"],
  [{ at: "graph" }, "Go to Graph"],
  [{ at: "add_source" }, "Add a source"],
  [{ at: "history" }, "Go to History"],
  [{ at: "health" }, "Go to Health"],
];

export function Palette() {
  const notes = useStore((s) => s.listing.notes);
  const files = useStore((s) => s.listing.files);
  const { open, go, set, createNote, openJournal } = useStore.getState();
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const q = query.trim();

  useEffect(() => {
    if (q.length < 2) return setHits([]);
    let live = true;
    const timer = window.setTimeout(() => {
      api
        .search(q, 12)
        .then((found) => live && setHits(found))
        .catch(() => live && setHits([]));
    }, 120);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [q]);

  const items = useMemo<Item[]>(() => {
    const out: Item[] = [];
    const named = q
      ? notes
          .map((n) => ({ n, rank: fuzzyRank(q, n.name) }))
          .filter((x): x is { n: (typeof notes)[number]; rank: number } => x.rank !== null)
          .sort((a, b) => a.rank - b.rank || b.n.mtime - a.n.mtime)
          .slice(0, 8)
          .map((x) => x.n)
      : [...notes].sort((a, b) => b.mtime - a.mtime).slice(0, 7);
    const seen = new Set(named.map((n) => n.path));
    for (const n of named) {
      out.push({
        key: `note:${n.path}`,
        icon: <KindDot kind={n.kind} />,
        label: n.name,
        run: () => open(n.path),
      });
    }
    for (const board of files.filter((f) => f.kind === "canvas" && q && fuzzyRank(q, f.name) !== null)) {
      out.push({
        key: `board:${board.path}`,
        icon: <KindDot kind="board" />,
        label: board.name,
        run: () => open(board.path),
      });
    }
    for (const h of hits.filter((h) => !seen.has(h.path)).slice(0, 6)) {
      out.push({
        key: `hit:${h.path}`,
        icon: <TextSearch aria-hidden />,
        label: h.name,
        sub: <Highlight snippet={h.snippet} />,
        run: () => open(h.path),
      });
    }
    if (q && !notes.some((n) => n.name.toLowerCase() === q.toLowerCase())) {
      out.push({
        key: "create",
        icon: <FilePlus2 aria-hidden />,
        label: `New note "${q}"`,
        run: () => createNote(q),
      });
    }
    const commands: Item[] = [
      {
        key: "daily",
        icon: <CalendarDays aria-hidden />,
        label: "Open today's journal entry",
        sub: <span className="kbd">Ctrl D</span>,
        run: () => openJournal(),
      },
      ...PLACES.map(([place, label]) => ({
        key: label,
        icon: <CornerDownLeft aria-hidden />,
        label,
        run: () => go(place),
      })),
      {
        key: "settings",
        icon: <CornerDownLeft aria-hidden />,
        label: "Settings",
        run: () => set({ settingsOpen: true }),
      },
    ];
    out.push(...commands.filter((c) => !q || fuzzyRank(q, String(c.label)) !== null));
    return out;
  }, [q, notes, files, hits, open, go, set, createNote, openJournal]);

  const active = Math.min(at, Math.max(0, items.length - 1));
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const close = () => set({ paletteOpen: false });
  const run = (item: Item | undefined) => {
    if (!item) return;
    close();
    void item.run();
  };

  return (
    <div className="scrim" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="palette glass" role="dialog" aria-modal="true" aria-label="Find or ask">
        <div className="palette-input">
          <Search aria-hidden />
          <input
            autoFocus
            value={query}
            placeholder="Find a note or board, search text, or type a new name"
            aria-label="Find"
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-list"
            spellCheck={false}
            onChange={(e) => {
              setQuery(e.target.value);
              setAt(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setAt((active + 1) % Math.max(1, items.length));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setAt((active - 1 + items.length) % Math.max(1, items.length));
              } else if (e.key === "Enter") {
                e.preventDefault();
                run(items[active]);
              } else if (e.key === "Escape") {
                e.preventDefault();
                close();
              }
            }}
          />
          <span className="kbd">Esc</span>
        </div>
        <div className="palette-list" id="palette-list" role="listbox" ref={list}>
          {items.map((item, i) => (
            <button
              key={item.key}
              type="button"
              role="option"
              className="palette-item"
              aria-selected={i === active}
              onMouseMove={() => i !== active && setAt(i)}
              onClick={() => run(item)}
            >
              {item.icon}
              <span className="ellipsis">{item.label}</span>
              {item.sub && <span className="sub">{item.sub}</span>}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
