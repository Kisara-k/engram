// Picking a note by name, for a board that wants one as a card.
import { useState } from "react";
import { useStore } from "../core/store";
import { fuzzyRank } from "../core/text";
import { Dialog, KindDot } from "../design/ui";

export function NotePicker(props: { onPick: (path: string | null) => void }) {
  const notes = useStore((s) => s.listing.notes);
  const [query, setQuery] = useState("");
  const { onPick } = props;
  const [close] = useState(() => () => onPick(null));
  const found = notes
    .flatMap((n) => {
      const rank = fuzzyRank(query, n.name);
      return rank === null || n.kind === "source-text" ? [] : [{ n, rank }];
    })
    .sort((a, b) => a.rank - b.rank || b.n.mtime - a.n.mtime)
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
          {found.map(({ n }) => (
            <button key={n.path} type="button" className="menu-row" onClick={() => onPick(n.path)}>
              <KindDot kind={n.kind} />
              <span className="ellipsis">{n.name}</span>
            </button>
          ))}
          {found.length === 0 && <p className="secondary">No note has that name.</p>}
        </div>
      </form>
    </Dialog>
  );
}
