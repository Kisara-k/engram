// One action step or one piece of evidence, as the lists show it: its words, where it comes from and,
// for a step, its state, changed in the idea's note.
import { useState } from "react";
import { api, type Entry, type StepOrigin, type StepState } from "../../core/api";
import { useStore } from "../../core/store";
import { Chip } from "../../design/ui";
import "./actions.css";

export const STATES: Record<StepState, string> = {
  suggested: "Suggested",
  planned: "Planned",
  done: "Done",
  dropped: "Dropped",
};

export const ORIGINS: Record<StepOrigin, string> = {
  source: "From a source",
  engram: "From Engram",
  mine: "Mine",
};

export const KINDS = {
  study: "Study",
  figure: "Figure",
  example: "Example",
  quote: "Quote",
  reference: "Reference",
} as const;

/** The passage and, outside the idea's own page, the idea and its sources. */
function Where(props: { entry: Entry; idea?: boolean }) {
  const { entry, idea } = props;
  const { open } = useStore.getState();
  const passage = entry.passage;
  return (
    <>
      {idea && (
        <Chip kind="idea" onClick={() => void open(entry.path)}>
          {entry.idea.name}
        </Chip>
      )}
      {idea &&
        entry.sources.map((source) => (
          <Chip key={source.path} kind="source" onClick={() => void open(source.path)}>
            {source.name}
          </Chip>
        ))}
      {passage?.path && (
        <button
          type="button"
          className="quiet-button small passage"
          onClick={() => void open(passage.path!, { anchor: passage.anchor })}
        >
          {passage.label && passage.label !== "passage" ? passage.label : "passage"}
        </button>
      )}
    </>
  );
}

/** Saves what is typed first, so that the line named is the one on disk. */
async function change(entry: Entry, to: { state?: StepState; text?: string }) {
  const { flushAll, fail } = useStore.getState();
  try {
    await flushAll();
    await api.stepSet(entry, to);
  } catch (e) {
    fail(e);
  }
}

export function StepRow(props: { entry: Entry; idea?: boolean }) {
  const { entry, idea } = props;
  const [editing, setEditing] = useState(false);
  const finished = entry.state === "done" || entry.state === "dropped";
  return (
    <li className={finished ? "entry finished" : "entry"}>
      <select
        className="review-select entry-state"
        aria-label={`State of: ${entry.text}`}
        value={entry.state ?? "suggested"}
        onChange={(e) => void change(entry, { state: e.target.value as StepState })}
      >
        {Object.entries(STATES).map(([value, label]) => (
          <option key={value} value={value}>
            {label}
          </option>
        ))}
      </select>
      <div className="entry-body">
        {editing ? (
          <input
            className="entry-input"
            aria-label="Words of the step"
            autoFocus
            defaultValue={entry.text}
            onBlur={(e) => {
              setEditing(false);
              const text = e.target.value.trim();
              if (text && text !== entry.text) void change(entry, { text });
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
              if (e.key === "Escape") setEditing(false);
            }}
          />
        ) : (
          <button
            type="button"
            className="entry-text"
            title="Change the words"
            onClick={() => setEditing(true)}
          >
            {entry.text}
          </button>
        )}
        <div className="entry-facts">
          {entry.origin && <span className="muted">{ORIGINS[entry.origin]}</span>}
          <Where entry={entry} idea={idea} />
          {idea && entry.reasons.length > 0 && <span className="entry-why">{entry.reasons.join(", ")}</span>}
        </div>
      </div>
    </li>
  );
}

export function EvidenceRow(props: { entry: Entry; idea?: boolean }) {
  const { entry, idea } = props;
  return (
    <li className="entry">
      <span className="entry-kind muted">{entry.kind ? KINDS[entry.kind] : "Evidence"}</span>
      <div className="entry-body">
        <span>{entry.text}</span>
        <div className="entry-facts">
          <Where entry={entry} idea={idea} />
        </div>
      </div>
    </li>
  );
}
