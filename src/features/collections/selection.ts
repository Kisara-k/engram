// Which items of a collection are selected. A click with Ctrl adds or takes one away, one with Shift
// takes everything from the last one on. What is not shown any more is not selected.
import { useMemo, useRef, useState } from "react";

export interface Selection {
  chosen: ReadonlySet<string>;
  /** The item at a place of the list, chosen with these keys held. */
  pick: (at: number, keys: { range?: boolean; add?: boolean }) => void;
  /** Where the next range starts, when nothing is picked first. */
  from: (at: number) => void;
  all: () => void;
  clear: () => void;
}

/** `paths` in the order shown; an item under two groups stands in it twice. */
export function useSelection(paths: string[]): Selection {
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const anchor = useRef<{ at: number; path: string } | null>(null);
  const chosen = useMemo(() => {
    if (picked.size === 0) return picked;
    const shown = new Set(paths);
    return new Set([...picked].filter((path) => shown.has(path)));
  }, [picked, paths]);

  const from = (at: number) => {
    anchor.current = { at, path: paths[at] };
  };
  const start = (at: number) => {
    const held = anchor.current;
    if (!held) return at;
    // The list may have been arranged anew since.
    const found = paths[held.at] === held.path ? held.at : paths.indexOf(held.path);
    return found < 0 ? at : found;
  };
  return {
    chosen,
    from,
    pick: (at, { range, add }) => {
      const path = paths[at];
      if (!path) return;
      if (range) {
        const first = start(at);
        const span = paths.slice(Math.min(first, at), Math.max(first, at) + 1);
        setPicked(new Set(add ? [...chosen, ...span] : span));
        from(first);
        return;
      }
      const next = new Set(chosen);
      if (!next.delete(path)) next.add(path);
      setPicked(next);
      from(at);
    },
    all: () => setPicked(new Set(paths)),
    clear: () => {
      anchor.current = null;
      setPicked(new Set());
    },
  };
}
