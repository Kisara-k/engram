// Find or ask (Ctrl+K): get to an item or a topic by name, alias or text, or hand the words to the
// Assistant. What is listed is decided in ./find.
import { ArrowRight, FilePlus2, MessageCircleQuestion, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { api, type SearchHit } from "../core/api";
import { useStore } from "../core/store";
import { Highlight, KindDot } from "../design/ui";
import { useOwnKinds } from "../core/kinds";
import { findRows, libraryRows, type FindRow } from "./find";

function RowIcon({ row }: { row: FindRow }) {
  if (row.kind === "topic")
    return (
      <span className="palette-hash" aria-hidden>
        #
      </span>
    );
  if (row.kind) return <KindDot kind={row.kind} />;
  if (row.action.do === "create") return <FilePlus2 aria-hidden />;
  if (row.action.do === "ask") return <MessageCircleQuestion aria-hidden />;
  return <ArrowRight aria-hidden />;
}

export function Palette() {
  const listing = useStore((s) => s.listing);
  const recent = useStore((s) => s.recent);
  const own = useOwnKinds();
  const { set } = useStore.getState();
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [at, setAt] = useState(0);
  const [library, setLibrary] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  const [opener] = useState(() => document.activeElement as HTMLElement | null);
  const q = query.trim();

  useEffect(() => {
    if (q.length < 2) return setHits([]);
    let live = true;
    const timer = window.setTimeout(() => {
      (library ? api.librarySearch : api.search)(q, 20)
        .then((found) => live && setHits(found))
        .catch(() => live && setHits([]));
    }, 120);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [q, library]);

  const rows = useMemo(
    () =>
      library
        ? libraryRows(q, hits)
        : findRows(
            q,
            listing,
            recent,
            hits,
            own.map((k) => k.name),
          ),
    [library, q, listing, recent, hits, own],
  );

  const active = Math.min(at, rows.length - 1);
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [active]);

  const close = () => {
    set({ paletteOpen: false });
    opener?.focus();
  };
  const run = (row: FindRow | undefined) => {
    if (!row) return;
    if (row.action.do === "scope") {
      setLibrary(row.action.library);
      setHits([]);
      setAt(0);
      return;
    }
    set({ paletteOpen: false });
    const s = useStore.getState();
    const action = row.action;
    if (action.do === "open") void s.open(action.path);
    else if (action.do === "topic") void s.go({ at: "topic", topic: action.topic });
    else if (action.do === "go") void s.go(action.place);
    else if (action.do === "journal") void s.openJournal();
    else if (action.do === "settings") set({ settingsOpen: true });
    else if (action.do === "create") void s.createNote(action.name);
    else if (action.do === "passage") void s.open(action.path, { anchor: action.anchor });
    else if (action.do === "ask") void s.ask(action.text);
  };

  return (
    <div className="dialog-backdrop top" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="dialog palette" role="dialog" aria-modal="true" aria-label="Find or ask">
        <div className="palette-input">
          <Search aria-hidden />
          <input
            autoFocus
            value={query}
            placeholder={library ? "Find in the texts you added" : "Find by name or text, or ask a question"}
            aria-label="Find or ask"
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-list"
            aria-activedescendant={`find-${active}`}
            spellCheck={false}
            onChange={(e) => {
              setQuery(e.target.value);
              setAt(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setAt((active + 1) % rows.length);
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setAt((active - 1 + rows.length) % rows.length);
              } else if (e.key === "Enter") {
                e.preventDefault();
                run(rows[active]);
              } else if (e.key === "Escape") {
                e.preventDefault();
                close();
              } else if (e.key === "Tab") {
                // The rows are reached with the arrows; nothing behind the dialog takes the keyboard.
                e.preventDefault();
              }
            }}
          />
          <span className="kbd">Esc</span>
        </div>
        <div className="palette-list" id="palette-list" role="listbox" aria-label="Results" ref={list}>
          {rows.map((row, i) => (
            <div key={row.key} role="presentation">
              {row.group && row.group !== rows[i - 1]?.group && (
                <div className="palette-group" role="presentation">
                  {row.group}
                </div>
              )}
              <button
                type="button"
                role="option"
                id={`find-${i}`}
                tabIndex={-1}
                className="palette-item"
                aria-selected={i === active}
                onMouseMove={() => i !== active && setAt(i)}
                onClick={() => run(row)}
              >
                <RowIcon row={row} />
                <span className="ellipsis">{row.label}</span>
                {row.hint && <span className="sub">{row.hint}</span>}
                {row.snippet && (
                  <span className="sub">
                    <Highlight snippet={row.snippet} />
                  </span>
                )}
              </button>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
