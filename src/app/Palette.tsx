// Find or ask (Ctrl+K): get to an item, a topic, a place or an action by name, alias or text, or hand
// the words to the Assistant. What is listed is decided in ./find.
import { ArrowRight, FilePlus2, MessageCircleQuestion, Search } from "lucide-react";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { api, type SearchHit } from "../core/api";
import { useStore } from "../core/store";
import { Chip, Highlight, KindDot } from "../design/ui";
import { undoLast } from "../features/history/undoLast";
import { useOwnKinds } from "../core/kinds";
import { filtersOf, findRows, readFilter, type FindRow } from "./find";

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

const NONE = { notes: [] as SearchHit[], texts: [] as SearchHit[] };

export function Palette() {
  const listing = useStore((s) => s.listing);
  const recent = useStore((s) => s.recent);
  const kinds = useOwnKinds();
  const own = useMemo(() => kinds.map((k) => k.name), [kinds]);
  const { set } = useStore.getState();
  const [query, setQuery] = useState("");
  const [chosen, setChosen] = useState<string | null>(null);
  const [hits, setHits] = useState(NONE);
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [opener] = useState(() => document.activeElement as HTMLElement | null);

  const filters = useMemo(() => filtersOf(listing, own), [listing, own]);
  // A kind typed before the words counts over the chip.
  const typed = useMemo(() => readFilter(query, filters), [query, filters]);
  const filter = typed.filter ?? chosen;
  const q = typed.q;

  useEffect(() => {
    if (q.length < 2 || filter === "topic" || filter === "board") return setHits(NONE);
    let live = true;
    const timer = window.setTimeout(() => {
      const none = Promise.resolve([] as SearchHit[]);
      Promise.all([
        filter === "text" ? none : api.search(q, filter ? 200 : 40),
        filter === null || filter === "text" ? api.librarySearch(q, filter ? 30 : 4) : none,
      ])
        .then(([notes, texts]) => live && setHits({ notes, texts }))
        .catch(() => live && setHits(NONE));
    }, 40);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [q, filter]);

  const rows = useMemo(
    () => findRows({ q, filter, listing, recent, hits: hits.notes, texts: hits.texts, own }),
    [q, filter, listing, recent, hits, own],
  );

  const active = Math.min(at, rows.length - 1);
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [active]);

  const close = () => {
    set({ paletteOpen: false });
    opener?.focus();
  };
  /** Shows one kind, or everything; a kind that was typed goes. */
  const narrow = (to: string | null) => {
    if (typed.filter) setQuery(q);
    setChosen(to);
    setAt(0);
    input.current?.focus();
  };
  const run = (row: FindRow | undefined, peek = false) => {
    if (!row) return;
    const action = row.action;
    if (action.do === "everything") return narrow(null);
    set({ paletteOpen: false });
    const s = useStore.getState();
    if (peek && (action.do === "open" || action.do === "passage")) return void s.openPeek(action.path);
    if (action.do === "open") void s.open(action.path);
    else if (action.do === "topic") void s.go({ at: "topic", topic: action.topic });
    else if (action.do === "go") void s.go(action.place);
    else if (action.do === "journal") void s.openJournal();
    else if (action.do === "settings") set({ settingsOpen: true });
    else if (action.do === "new_note") set({ newNoteOpen: true });
    else if (action.do === "shortcuts") set({ shortcutsOpen: true });
    else if (action.do === "undo") void undoLast();
    else if (action.do === "create") void s.createNote(action.name);
    else if (action.do === "passage") void s.open(action.path, { anchor: action.anchor });
    else if (action.do === "ask") void s.ask(action.text);
  };

  const ring = [null, ...filters.map((f) => f.id)];
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "ArrowDown") setAt((active + 1) % rows.length);
    else if (e.key === "ArrowUp") setAt((active - 1 + rows.length) % rows.length);
    else if (e.key === "Enter") run(rows[active], e.ctrlKey || e.metaKey);
    else if (e.key === "Escape") close();
    // The rows are reached with the arrows; nothing behind the dialog takes the keyboard.
    else if (e.key === "Tab")
      narrow(ring[(ring.indexOf(filter) + (e.shiftKey ? -1 : 1) + ring.length) % ring.length]);
    else if (e.key === "Backspace" && query === "" && chosen) narrow(null);
    else return;
    e.preventDefault();
  };

  return (
    <div className="dialog-backdrop top" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="dialog palette" role="dialog" aria-modal="true" aria-label="Find or ask">
        <div className="palette-input">
          <Search aria-hidden />
          <input
            ref={input}
            autoFocus
            value={query}
            placeholder="Find by name or text, or ask a question"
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
            onKeyDown={onKeyDown}
          />
          <span className="kbd">Esc</span>
        </div>
        {filters.length > 1 && (
          // Pressing a chip leaves the keyboard in the field.
          <div
            className="palette-filters"
            role="group"
            aria-label="Show only"
            onMouseDown={(e) => e.preventDefault()}
          >
            <Chip selected={filter === null} onClick={() => narrow(null)}>
              All
            </Chip>
            {filters.map((f) => (
              <Chip
                key={f.id}
                selected={filter === f.id}
                onClick={() => narrow(filter === f.id ? null : f.id)}
              >
                {f.label}
              </Chip>
            ))}
          </div>
        )}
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
                onClick={(e) => run(row, e.ctrlKey || e.metaKey)}
              >
                <RowIcon row={row} />
                <span className="palette-found">
                  <span className="ellipsis">
                    <Highlight snippet={row.marked ?? row.label} />
                  </span>
                  {row.why && (
                    <span className="palette-why">
                      {row.within && <span className="palette-within">{row.within} </span>}
                      <Highlight snippet={row.why} />
                    </span>
                  )}
                </span>
                {row.replaced && <Chip>Replaced</Chip>}
                {row.hint && <span className="sub">{row.hint}</span>}
              </button>
            </div>
          ))}
        </div>
        <div className="palette-keys" aria-hidden>
          <span>
            <kbd className="kbd">Enter</kbd> open
          </span>
          <span>
            <kbd className="kbd">Ctrl Enter</kbd> open beside
          </span>
          {filters.length > 1 && (
            <span>
              <kbd className="kbd">Tab</kbd> one kind
            </span>
          )}
        </div>
      </div>
    </div>
  );
}
