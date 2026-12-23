// What the second brain says to do, and what supports it: everything, or one topic.
import { useState } from "react";
import type { EntryQuery, EvidenceKind, StepOrigin, StepState } from "../../core/api";
import { useStore } from "../../core/store";
import { EmptyState, LoadingRows } from "../../design/ui";
import { EvidenceRow, KINDS, ORIGINS, STATES, StepRow } from "./EntryRows";
import { useEntries } from "./IdeaEntries";

const SHOWN: Record<string, StepState[]> = {
  open: ["planned", "suggested"],
  planned: ["planned"],
  done: ["done"],
  dropped: ["dropped"],
  all: [],
};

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
      <section className="panel glass" aria-label="Action steps">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>{what === "steps" ? "Action steps" : "Evidence"}</h2>
            </div>
            <div className="action-filters">
              <div className="segmented" role="group" aria-label="What to list">
                <button type="button" aria-pressed={what === "steps"} onClick={() => setWhat("steps")}>
                  Action steps
                </button>
                <button type="button" aria-pressed={what === "evidence"} onClick={() => setWhat("evidence")}>
                  Evidence
                </button>
              </div>
              <select
                className="review-select"
                aria-label="Topic"
                value={topic}
                onChange={(e) => setTopic(e.target.value)}
              >
                <option value="">All topics</option>
                {tags
                  .filter((t) => t.tag !== "source")
                  .map((t) => (
                    <option key={t.tag} value={t.tag}>
                      {t.tag}
                    </option>
                  ))}
              </select>
              {what === "steps" ? (
                <>
                  <select
                    className="review-select"
                    aria-label="State"
                    value={shown}
                    onChange={(e) => setShown(e.target.value)}
                  >
                    <option value="open">Planned and suggested</option>
                    {(["planned", "done", "dropped"] as const).map((state) => (
                      <option key={state} value={state}>
                        {STATES[state]}
                      </option>
                    ))}
                    <option value="all">Every state</option>
                  </select>
                  <select
                    className="review-select"
                    aria-label="Origin"
                    value={origin}
                    onChange={(e) => setOrigin(e.target.value as StepOrigin | "")}
                  >
                    <option value="">From anyone</option>
                    {Object.entries(ORIGINS).map(([value, label]) => (
                      <option key={value} value={value}>
                        {label}
                      </option>
                    ))}
                  </select>
                </>
              ) : (
                <select
                  className="review-select"
                  aria-label="Kind"
                  value={kind}
                  onChange={(e) => setKind(e.target.value as EvidenceKind | "")}
                >
                  <option value="">Every kind</option>
                  {Object.entries(KINDS).map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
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
            ) : (
              <ul className="entry-list">
                {entries.map((entry) =>
                  what === "steps" ? (
                    <StepRow key={`${entry.path}:${entry.line}`} entry={entry} idea />
                  ) : (
                    <EvidenceRow key={`${entry.path}:${entry.line}`} entry={entry} idea />
                  ),
                )}
              </ul>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
