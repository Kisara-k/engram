// What the second brain says to do, and what supports it: everything, or one topic.
import { useState } from "react";
import type { Entry, EntryQuery, EvidenceKind, StepOrigin, StepState } from "../../core/api";
import { useStore } from "../../core/store";
import { optionsOf, wordsOf } from "../../design/options";
import { EmptyState, LoadingRows } from "../../design/ui";
import { Combobox, Select } from "../../theme-kit/ui/Combobox";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { EvidenceRow, KINDS, ORIGINS, STATES, StepRow } from "./EntryRows";
import { useEntries } from "./IdeaEntries";

const SHOWN: Record<string, StepState[]> = {
  open: ["planned", "suggested"],
  planned: ["planned"],
  done: ["done"],
  dropped: ["dropped"],
  all: [],
};

const LISTS = [
  { value: "steps", label: "Action steps" },
  { value: "evidence", label: "Evidence" },
] as const;
const { planned, done, dropped } = STATES;
const STATE_OPTIONS = optionsOf({
  open: "Planned and suggested",
  planned,
  done,
  dropped,
  all: "Every state",
});
const ORIGIN_OPTIONS = [{ value: "", label: "From anyone" }, ...optionsOf(ORIGINS)];
const KIND_OPTIONS = [{ value: "", label: "Every kind" }, ...optionsOf(KINDS)];

/** The steps in their order, each run of one state under its name. */
function StepLists(props: { entries: Entry[] }) {
  const { entries } = props;
  const states = [...new Set(entries.map((e) => e.state ?? "suggested"))];
  return states.map((state) => (
    <section key={state} className="step-group" aria-label={STATES[state]}>
      {states.length > 1 && <h3 className="section-label">{STATES[state]}</h3>}
      <ul className="entry-list">
        {entries
          .filter((e) => (e.state ?? "suggested") === state)
          .map((entry) => (
            <StepRow key={`${entry.path}:${entry.line}`} entry={entry} idea />
          ))}
      </ul>
    </section>
  ));
}

export function ActionsView(props: { topic?: string }) {
  const tags = useStore((s) => s.listing.tags);
  const [what, setWhat] = useState<"steps" | "evidence">("steps");
  const [topic, setTopic] = useState(props.topic ?? "");
  const [shown, setShown] = useState("open");
  const [origin, setOrigin] = useState<StepOrigin | "">("");
  const [kind, setKind] = useState<EvidenceKind | "">("");

  const query: EntryQuery =
    what === "steps"
      ? { what, topic, states: SHOWN[shown], origins: origin ? [origin] : [] }
      : { what, topic, kinds: kind ? [kind] : [] };
  const entries = useEntries(query);

  return (
    <div className="main single">
      <section className="panel card flush" aria-label="Action steps">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>{what === "steps" ? "Action steps" : "Evidence"}</h2>
            </div>
            <div className="action-filters">
              <ToggleBar aria-label="What to list" options={LISTS} value={what} onChange={setWhat} />
              <Combobox
                aria-label="Topic"
                value={topic}
                onChange={setTopic}
                options={[
                  { value: "", label: "All topics" },
                  ...wordsOf(tags.map((t) => t.tag).filter((t) => t !== "source")),
                ]}
              />
              {what === "steps" ? (
                <>
                  <Select aria-label="State" value={shown} onChange={setShown} options={STATE_OPTIONS} />
                  <Select
                    aria-label="Origin"
                    value={origin}
                    onChange={(value) => setOrigin(value as StepOrigin | "")}
                    options={ORIGIN_OPTIONS}
                  />
                </>
              ) : (
                <Select
                  aria-label="Kind"
                  value={kind}
                  onChange={(value) => setKind(value as EvidenceKind | "")}
                  options={KIND_OPTIONS}
                />
              )}
            </div>
            {entries === null ? (
              <LoadingRows />
            ) : entries.length === 0 ? (
              <EmptyState>
                {what === "steps"
                  ? "No action steps here. Add a source and ask for them, or write one on an idea."
                  : "No evidence here yet. It comes with the sources you add."}
              </EmptyState>
            ) : what === "steps" ? (
              <StepLists entries={entries} />
            ) : (
              <ul className="entry-list">
                {entries.map((entry) => (
                  <EvidenceRow key={`${entry.path}:${entry.line}`} entry={entry} idea />
                ))}
              </ul>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
