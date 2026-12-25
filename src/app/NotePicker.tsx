// Picking a note by name, for a board that wants one as a card.
import { useState } from "react";
import { useStore } from "../core/store";
import { Dialog, KindDot } from "../design/ui";
import { matchItem, noteItems } from "./find";

export function NotePicker(props: { onPick: (path: string | null) => void }) {
  const listing = useStore((s) => s.listing);
  const [query, setQuery] = useState("");
  const { onPick } = props;
  const [close] = useState(() => () => onPick(null));
  const found = noteItems(listing)
    .flatMap((n) => {
      const match = matchItem(query, n);
      return match ? [{ n, ...match }] : [];
    })
    .sort((a, b) => a.rank - b.rank || b.n.changed - a.n.changed)
    .slice(0, 8);

  return (
    <Dialog title="Add a note to the board" onClose={close} narrow>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          if (found[0]) onPick(found[0].n.path);
        }}
      >
        <input
          className="input"
          aria-label="Name of the note"
          placeholder="Find a note by name"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          spellCheck={false}
        />
        <div className="stack">
          {found.map(({ n, hint }) => (
            <button key={n.path} type="button" className="menu-row" onClick={() => onPick(n.path)}>
              <KindDot kind={n.kind} />
              <span className="ellipsis">{n.title}</span>
              {hint && <span className="secondary">{hint}</span>}
            </button>
          ))}
          {found.length === 0 && <p className="secondary">No note has that name.</p>}
        </div>
      </form>
    </Dialog>
  );
}
