// The text of a source: its paragraphs with the ideas that rest on them beside each. Drawn in groups
// of about a screen: the group in view first, the others in short steps after it, and the browser
// leaves out the layout of those far from the view (`content-visibility` in reader.css).
import { memo, useEffect, useState } from "react";
import type { Beside } from "../../core/api";
import { useStore } from "../../core/store";
import { Markdown } from "../../design/Markdown";
import { KindDot } from "../../design/ui";
import { linesOf, type Piece } from "./split";

const RESTS = { idea: null, evidence: "Evidence", step: "Action step" } as const;

function Notes(props: { notes: Beside[]; onLeave: () => void }) {
  const { open, openPeek } = useStore.getState();
  return (
    <span className="read-notes">
      {props.notes.map(({ idea, what }) => (
        <button
          key={idea.path}
          type="button"
          className="read-note"
          onClick={(e) => {
            if (e.ctrlKey || e.metaKey) return void openPeek(idea.path);
            props.onLeave();
            void open(idea.path);
          }}
        >
          <span className="read-note-name with-mark">
            <KindDot kind={idea.kind} />
            <span>{idea.name}</span>
          </span>
          {RESTS[what] && <span className="faint">{RESTS[what]}</span>}
        </button>
      ))}
    </span>
  );
}

const Group = memo(function Group(props: {
  pieces: Piece[];
  first: number;
  drawn: boolean;
  path: string;
  beside: Map<string, Beside[]>;
  lit: number | null;
  onLeave: () => void;
}) {
  const { pieces, first, drawn, path, beside, lit, onLeave } = props;
  return (
    <div
      className={drawn ? "read-group" : "read-group waiting"}
      style={{ "--lines": linesOf(pieces) } as React.CSSProperties}
    >
      {drawn &&
        pieces.map((piece, i) => {
          const notes = piece.block ? beside.get(piece.block) : undefined;
          const names = [
            "read-piece",
            piece.level > 0 && "heading",
            notes && "rests",
            first + i === lit && "lit",
          ];
          return (
            <div
              key={i}
              data-at={first + i}
              data-block={piece.block ?? undefined}
              className={names.filter(Boolean).join(" ")}
            >
              {notes && <Notes notes={notes} onLeave={onLeave} />}
              <div className="read-text">
                <Markdown text={piece.text} from={path} />
              </div>
            </div>
          );
        })}
    </div>
  );
});

export function ReadingText(props: {
  groups: Piece[][];
  path: string;
  beside: Map<string, Beside[]>;
  /** The piece to have on screen first. */
  wanted: number;
  lit: number | null;
  onLeave: () => void;
}) {
  const { groups, wanted } = props;
  const firsts: number[] = [];
  let count = 0;
  for (const group of groups) {
    firsts.push(count);
    count += group.length;
  }
  const at = Math.max(0, firsts.filter((f) => f <= wanted).length - 1);
  // Around the wanted group and growing from there.
  const [drawn, setDrawn] = useState<[from: number, to: number]>([at - 1, at + 2]);
  const [from, to] = at >= drawn[0] && at < drawn[1] ? drawn : [at - 1, at + 2];
  const all = from <= 0 && to >= groups.length;
  useEffect(() => {
    if (all) return;
    const timer = window.setTimeout(() => setDrawn([from - 2, to + 4]), 0);
    return () => window.clearTimeout(timer);
  }, [all, from, to]);

  return groups.map((pieces, i) => (
    <Group
      key={i}
      pieces={pieces}
      first={firsts[i]}
      drawn={i >= from && i < to}
      path={props.path}
      beside={props.beside}
      lit={
        props.lit !== null && props.lit >= firsts[i] && props.lit < firsts[i] + pieces.length
          ? props.lit
          : null
      }
      onLeave={props.onLeave}
    />
  ));
}
