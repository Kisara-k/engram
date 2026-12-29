// One action step or one piece of evidence, as the lists show it: its words, where it comes from and,
// for a step, its state, changed in the idea's note.
import { useState } from "react";
import { api, type Entry, type StepOrigin, type StepState } from "../../core/api";
import { useStore } from "../../core/store";
import { optionsOf } from "../../design/options";
import { Chip } from "../../design/ui";
import { Select } from "../../theme-kit/ui/Combobox";
import { PlanForm, StepText } from "./PlanForm";
import { beginPlan, readPlan, usePlanning } from "./plan";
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
  experience: "My experience",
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
          className="btn ghost small passage"
          onClick={() => void open(passage.path!, { anchor: passage.anchor })}
        >
          {passage.label && passage.label !== "passage" ? passage.label : "passage"}
        </button>
      )}
    </>
  );
}

/** Saves what is typed first, so that the line named is the one on disk. Gives the step as it is
 * then written, or null when it could not be changed. */
export async function changeStep(
  entry: Entry,
  to: { state?: StepState; text?: string },
): Promise<Entry | null> {
  const { flushAll, fail } = useStore.getState();
  try {
    await flushAll();
    return { ...entry, ...to, written: await api.stepSet(entry, to) };
  } catch (e) {
    fail(e);
    return null;
  }
}

const STATE_OPTIONS = optionsOf(STATES);

export function StepRow(props: { entry: Entry; idea?: boolean }) {
  const { entry, idea } = props;
  const [editing, setEditing] = useState(false);
  const planning = usePlanning((s) => s.planning);
  const finished = entry.state === "done" || entry.state === "dropped";
  const offered =
    !finished &&
    planning?.entry.path === entry.path &&
    planning.entry.line === entry.line &&
    planning.entry.text === entry.text;
  const plan = readPlan(entry.text);
  const stop = () => {
    setEditing(false);
    if (offered) usePlanning.setState({ planning: null });
  };
  const setState = async (state: StepState) => {
    const changed = await changeStep(entry, { state });
    // The plan is made of a step just taken on; one that names its moment is one already.
    if (changed && state === "planned" && entry.state !== "planned" && !plan) beginPlan(changed);
  };
  return (
    <li className={finished ? "entry finished" : "entry"}>
      <Select
        className="entry-state"
        aria-label={`State of: ${entry.text}`}
        value={entry.state ?? "suggested"}
        onChange={(state) => void setState(state as StepState)}
        options={STATE_OPTIONS}
      />
      <div className="entry-body">
        {offered ? (
          <PlanForm entry={planning.entry} draft={planning.draft} onSave={changeStep} onDone={stop} />
        ) : editing && plan ? (
          <PlanForm entry={entry} plan={plan} onSave={changeStep} onDone={stop} />
        ) : editing ? (
          <input
            className="input entry-input"
            aria-label="Words of the step"
            autoFocus
            defaultValue={entry.text}
            onBlur={(e) => {
              setEditing(false);
              const text = e.target.value.trim();
              if (text && text !== entry.text) void changeStep(entry, { text });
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
            <StepText text={entry.text} />
          </button>
        )}
        <div className="entry-facts">
          {entry.state === "planned" && !plan && !offered && !editing && (
            <button type="button" className="btn ghost small passage" onClick={() => beginPlan(entry)}>
              Say when
            </button>
          )}
          {entry.origin && <span className="secondary">{ORIGINS[entry.origin]}</span>}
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
      <span className="entry-kind secondary">{entry.kind ? KINDS[entry.kind] : "Evidence"}</span>
      <div className="entry-body">
        <span>{entry.text}</span>
        <div className="entry-facts">
          <Where entry={entry} idea={idea} />
        </div>
      </div>
    </li>
  );
}
