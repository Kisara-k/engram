// One idea of a review: whether to keep it, how much it matters, where it goes and what it links to.
import { memo, useState } from "react";
import type { IdeaPatch, ReviewCite, ReviewIdea, ReviewStep, Strength } from "../../core/api";
import { Markdown } from "../../design/Markdown";
import { StrengthBars } from "../../design/ui";
import { KINDS, ORIGINS, STATES } from "../actions/EntryRows";
import { noteName, placeFrom, placeValue, RELATION } from "./text";

/** A text field that reports its value when left, so typing stays quick in a long review. */
function Field(props: {
  label: string;
  value: string;
  className: string;
  line?: boolean;
  onCommit: (value: string) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const shared = {
    className: props.className,
    "aria-label": props.label,
    value: draft ?? props.value,
    onBlur: () => {
      if (draft !== null && draft !== props.value) props.onCommit(draft);
      setDraft(null);
    },
  };
  return props.line ? (
    <input {...shared} onChange={(e) => setDraft(e.target.value)} />
  ) : (
    <textarea {...shared} onChange={(e) => setDraft(e.target.value)} />
  );
}

const STANCES = {
  stated: "You said this",
  accepted: "Suggested to you, and you took it up",
  suggested: "Suggested to you only",
  rejected: "You turned this down",
} as const;

const names = (text: string) =>
  text
    .split(",")
    .map((n) => n.trim())
    .filter(Boolean);

const RELATIONS = Object.keys(RELATION) as (keyof typeof RELATION)[];

const lines = (text: string) =>
  text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);

/** Steps as edited: a line that was there keeps its origin and passage, a new one is the owner's. */
const editedSteps = (text: string, before: ReviewStep[]): ReviewStep[] =>
  lines(text).map(
    (line) =>
      before.find((s) => s.text === line) ?? {
        text: line,
        origin: "mine",
        quote: null,
        paragraph: null,
        passage: null,
      },
  );

const citeLine = (c: ReviewCite) => `${KINDS[c.kind]}: ${c.text}`;

/** Evidence as edited, one "Kind: words" per line; a line without a kind is a reference. */
const editedCites = (text: string, before: ReviewCite[]): ReviewCite[] =>
  lines(text).map((line) => {
    const known = before.find((c) => citeLine(c) === line);
    if (known) return known;
    const [, label, words] = /^([A-Za-z]+):\s*(.*)$/.exec(line) ?? [];
    const kind = (Object.keys(KINDS) as (keyof typeof KINDS)[]).find(
      (k) => k.toLowerCase() === label?.toLowerCase(),
    );
    return {
      kind: kind ?? "reference",
      text: kind ? words : line,
      quote: null,
      paragraph: null,
      passage: null,
    };
  });

export const IdeaRow = memo(function IdeaRow(props: {
  idea: ReviewIdea;
  /** The topic is one no note has yet. */
  newTopic: boolean;
  onChange: (patch: IdeaPatch) => void;
}) {
  const { idea, newTopic, onChange } = props;
  const { id } = idea;
  const known = idea.place.kind === "covered" ? noteName(idea.place.note) : null;
  const off = !idea.ticked;
  const [opened, setOpened] = useState(false);

  return (
    <article className={`idea review-idea ${off ? "off" : ""}`} aria-label={idea.title}>
      <input
        type="checkbox"
        checked={idea.ticked}
        aria-label={`Keep: ${idea.title}`}
        title={known ? `Add this source to ${known}` : "Keep this idea"}
        onChange={(e) => onChange({ id, ticked: e.target.checked })}
      />
      <div className="review-idea-body">
        <div className="review-head">
          {opened ? (
            <Field
              line
              className="idea-title"
              label="Idea title"
              value={idea.title}
              onCommit={(title) => title.trim() && onChange({ id, title })}
            />
          ) : (
            <h4 className="review-title">{idea.title}</h4>
          )}
          <button
            type="button"
            className="quiet-button small"
            aria-expanded={opened}
            aria-label={`${opened ? "Close" : "Edit"}: ${idea.title}`}
            onClick={() => setOpened(!opened)}
          >
            {opened ? "Done" : "Edit"}
          </button>
        </div>
        <div className="row wrap">
          <div className="segmented" role="group" aria-label="Importance">
            {(["high", "low"] as const).map((level) => (
              <button
                key={level}
                type="button"
                aria-pressed={idea.importance === level}
                onClick={() => onChange({ id, importance: level })}
              >
                {level === "high" ? "High" : "Low"}
              </button>
            ))}
          </div>
          <select
            className="review-select"
            aria-label="Place"
            value={placeValue(idea.place)}
            onChange={(e) => onChange({ id, place: placeFrom(e.target.value) })}
          >
            <option value="new">New note</option>
            {idea.candidates.map((path) => (
              <option key={`a${path}`} value={`add_to:${path}`}>
                Add to {noteName(path)}
              </option>
            ))}
            {idea.candidates.map((path) => (
              <option key={`c${path}`} value={`covered:${path}`}>
                Already in {noteName(path)}
              </option>
            ))}
          </select>
        </div>
        {idea.stance && <p className="review-reason">{STANCES[idea.stance]}</p>}
        {known && <p className="review-reason">{known} already says this. It gains this source.</p>}
        {idea.place.kind === "new" && (
          <div className="row wrap review-topic">
            <label className="row">
              <span className="review-label">Topic</span>
              <input
                key={idea.topic}
                className="review-select"
                size={Math.max(20, idea.topic.length + 2)}
                list="review-topics"
                defaultValue={idea.topic}
                placeholder="None"
                spellCheck={false}
                onBlur={(e) => e.target.value !== idea.topic && onChange({ id, topic: e.target.value })}
                onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
              />
            </label>
            {newTopic && (
              <>
                <span className="review-reason grow">New topic. {idea.topic_reason}</span>
                <button
                  type="button"
                  className="quiet-button small"
                  onClick={() => onChange({ id, topic: "" })}
                >
                  Leave it out
                </button>
              </>
            )}
          </div>
        )}
        {!opened && (
          <>
            <Markdown text={idea.body} from="Ideas/review.md" embedded />
            {idea.examples.length > 0 && (
              <div className="review-list">
                <span className="review-label">Examples</span>
                <ul>
                  {idea.examples.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </div>
            )}
            {idea.actions.length > 0 && (
              <div className="review-list">
                <span className="review-label">Action steps</span>
                <ul>
                  {idea.actions.map((step) => (
                    <li key={step.text}>
                      {step.text}
                      {(step.state || step.origin) && (
                        <span className="muted">
                          {" "}
                          (
                          {[step.state && STATES[step.state], step.origin && ORIGINS[step.origin]]
                            .filter(Boolean)
                            .join(", ")}
                          )
                        </span>
                      )}
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {idea.evidence.length > 0 && (
              <div className="review-list">
                <span className="review-label">Evidence</span>
                <ul>
                  {idea.evidence.map((cite) => (
                    <li key={citeLine(cite)}>
                      <span className="muted">{KINDS[cite.kind]}:</span> {cite.text}
                      {cite.passage === null && <span className="muted"> (no passage found)</span>}
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {idea.links.some((l) => l.ticked) && (
              <ul className="review-ties" aria-label="Links">
                {idea.links
                  .filter((l) => l.ticked)
                  .map((link) => (
                    <li key={link.note}>
                      <span className="muted">{RELATION[link.relation]}</span> {noteName(link.note)}
                      <StrengthBars strength={link.strength} />
                    </li>
                  ))}
              </ul>
            )}
          </>
        )}
        {opened && idea.reason && <p className="review-reason">{idea.reason}</p>}
        {opened && (
          <Field
            className="idea-body"
            label="Idea text"
            value={idea.body}
            onCommit={(body) => onChange({ id, body })}
          />
        )}
        {opened && idea.examples.length > 0 && (
          <div className="review-list">
            <span className="review-label">Examples, one per line</span>
            <Field
              className="idea-body"
              label="Examples"
              value={idea.examples.join("\n")}
              onCommit={(text) => onChange({ id, examples: lines(text) })}
            />
          </div>
        )}
        {opened && (
          <>
            <div className="review-list">
              <span className="review-label">Action steps, one per line</span>
              <Field
                className="idea-body"
                label="Action steps"
                value={idea.actions.map((a) => a.text).join("\n")}
                onCommit={(text) => onChange({ id, actions: editedSteps(text, idea.actions) })}
              />
            </div>
            <div className="review-list">
              <span className="review-label">Evidence, one per line as Study: words</span>
              <Field
                className="idea-body"
                label="Evidence"
                value={idea.evidence.map(citeLine).join("\n")}
                onCommit={(text) => onChange({ id, evidence: editedCites(text, idea.evidence) })}
              />
            </div>
          </>
        )}
        {opened && (
          <>
            {(
              [
                ["Further topics, separated by commas", "tags", idea.tags],
                ["Concepts, separated by commas", "concepts", idea.concepts],
              ] as const
            ).map(([label, key, value]) => (
              <div key={key} className="review-list">
                <span className="review-label">{label}</span>
                <Field
                  line
                  className="review-select"
                  label={label}
                  value={value.join(", ")}
                  onCommit={(text) => onChange({ id, [key]: names(text) })}
                />
              </div>
            ))}
            <div className="review-list">
              <span className="review-label">Quote, word for word from the source</span>
              <Field
                className="idea-body"
                label="Quote"
                value={idea.quote ?? ""}
                onCommit={(quote) => onChange({ id, quote })}
              />
            </div>
          </>
        )}
        {!opened && idea.quote && <div className="idea-quote">{idea.quote}</div>}
        {idea.quote && idea.passage === null && (
          <p className="review-reason">Not found word for word in the source, so no passage is linked.</p>
        )}
        {opened && idea.candidates.some((c) => !idea.links.some((l) => l.note === c)) && (
          <select
            className="review-select"
            aria-label="Add a link"
            value=""
            onChange={(e) =>
              onChange({
                id,
                links: [
                  ...idea.links,
                  { note: e.target.value, relation: "supports", strength: "medium", ticked: true },
                ],
              })
            }
          >
            <option value="">Add a link to…</option>
            {idea.candidates
              .filter((c) => !idea.links.some((l) => l.note === c))
              .map((c) => (
                <option key={c} value={c}>
                  {noteName(c)}
                </option>
              ))}
          </select>
        )}
        {opened && idea.links.length > 0 && (
          <ul className="review-links" aria-label="Links">
            {idea.links.map((link, at) => {
              const change = (patch: Partial<typeof link>) =>
                onChange({ id, links: idea.links.map((l, i) => (i === at ? { ...l, ...patch } : l)) });
              const name = noteName(link.note);
              return (
                <li key={link.note}>
                  <label title={link.note}>
                    <input
                      type="checkbox"
                      checked={link.ticked}
                      onChange={(e) => change({ ticked: e.target.checked })}
                    />
                    <span>{name}</span>
                  </label>
                  <select
                    className="review-select"
                    aria-label={`Relation to ${name}`}
                    value={link.relation}
                    onChange={(e) => change({ relation: e.target.value as typeof link.relation })}
                  >
                    {RELATIONS.map((relation) => (
                      <option key={relation} value={relation}>
                        {RELATION[relation]}
                      </option>
                    ))}
                  </select>
                  <select
                    className="review-select"
                    aria-label={`Strength of the link to ${name}`}
                    value={link.strength}
                    onChange={(e) => change({ strength: e.target.value as Strength })}
                  >
                    <option value="strong">Strong</option>
                    <option value="medium">Medium</option>
                    <option value="weak">Weak</option>
                  </select>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </article>
  );
});
