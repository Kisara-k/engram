// One idea of a review: whether to keep it, how much it matters, where it goes and what it links to.
import { memo, useState } from "react";
import type { IdeaPatch, ReviewIdea, Strength } from "../../core/api";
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

const lines = (text: string) =>
  text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);

export const IdeaRow = memo(function IdeaRow(props: {
  idea: ReviewIdea;
  onChange: (patch: IdeaPatch) => void;
}) {
  const { idea, onChange } = props;
  const { id } = idea;
  const covered = idea.place.kind === "covered";
  const off = !idea.ticked || covered;

  return (
    <article className={`idea review-idea ${off ? "off" : ""}`} aria-label={idea.title}>
      <input
        type="checkbox"
        checked={idea.ticked && !covered}
        disabled={covered}
        aria-label={`Keep: ${idea.title}`}
        title={covered ? "A note already says this. Change the place to save it." : "Keep this idea"}
        onChange={(e) => onChange({ id, ticked: e.target.checked })}
      />
      <div className="review-idea-body">
        <Field
          line
          className="idea-title"
          label="Idea title"
          value={idea.title}
          onCommit={(title) => title.trim() && onChange({ id, title })}
        />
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
        {idea.reason && <p className="review-reason">{idea.reason}</p>}
        <Field
          className="idea-body"
          label="Idea text"
          value={idea.body}
          onCommit={(body) => onChange({ id, body })}
        />
        {idea.examples.length > 0 && (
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
        {idea.actions.length > 0 && (
          <div className="review-list">
            <span className="review-label">Action steps, one per line</span>
            <Field
              className="idea-body"
              label="Action steps"
              value={idea.actions.join("\n")}
              onCommit={(text) => onChange({ id, actions: lines(text) })}
            />
          </div>
        )}
        {idea.quote && <div className="idea-quote">{idea.quote}</div>}
        {idea.links.length > 0 && (
          <ul className="review-links" aria-label="Links">
            {idea.links.map((link, at) => {
              const change = (patch: { ticked?: boolean; strength?: Strength }) =>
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
                    <span>
                      <span className="muted">{RELATION[link.relation]}</span> <b>{name}</b>
                    </span>
                  </label>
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
