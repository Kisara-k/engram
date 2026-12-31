// One idea of a review: whether to keep it, how much it matters, where it goes and what it links to.
import { memo, useEffect, useRef } from "react";
import type { IdeaPatch, ReviewCite, ReviewIdea, ReviewStep, Strength } from "../../core/api";
import { useOwnKinds } from "../../core/kinds";
import { kindLabel } from "../../core/store";
import { Markdown } from "../../design/Markdown";
import { optionsOf } from "../../design/options";
import { StrengthBars } from "../../design/ui";
import { Select } from "../../theme-kit/ui/Combobox";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { KINDS, ORIGINS, STATES } from "../actions/EntryRows";
import { Field, TopicField } from "./fields";
import { Gain } from "./Gain";
import { doubtOf, noteName, placeFrom, placeValue, RELATION } from "./text";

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

const RELATIONS = optionsOf(RELATION);
const STRENGTHS = optionsOf({ strong: "Strong", medium: "Medium", weak: "Weak" });
const IMPORTANCE = [
  { value: "high", label: "High", title: "High importance (H)" },
  { value: "low", label: "Low", title: "Low importance (L)" },
] as const;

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
  topics: string[];
  /** The review it is in. */
  review: number;
  opened: boolean;
  onOpen: (id: number, opened: boolean) => void;
  onPassage: (id: number) => void;
  onChange: (patch: IdeaPatch) => void;
  /** Resolves once the changes made so far are saved. */
  settled: () => Promise<unknown>;
  /** The title of its source, when the review has more than one. */
  from?: string;
  /** The title of the idea of another source that it says again, and of that source. */
  repeats?: string;
  repeatsFrom?: string;
}) {
  const { idea, newTopic, topics, onChange, from, opened } = props;
  const { repeats, repeatsFrom } = props;
  // A repeat adds its source to the other idea, so it has no place, kind or topic of its own.
  const own = repeats === undefined;
  const { id } = idea;
  const kinds = useOwnKinds();
  const goesTo = own && idea.place.kind !== "new" ? noteName(idea.place.note) : null;
  const known = idea.place.kind === "covered";
  const doubt = doubtOf(idea);
  const off = !idea.ticked;
  const title = useRef<HTMLInputElement>(null);
  const wasOpened = useRef(opened);
  useEffect(() => {
    if (opened && !wasOpened.current) title.current?.focus();
    wasOpened.current = opened;
  }, [opened]);

  return (
    <article
      className={`idea review-idea ${off ? "off" : ""}`}
      aria-label={idea.title}
      data-idea={id}
      tabIndex={-1}
    >
      <input
        type="checkbox"
        checked={idea.ticked}
        aria-label={`Keep: ${idea.title}`}
        title={
          !own
            ? "Add this source to that idea (Space)"
            : goesTo && known
              ? `Add this source to ${goesTo} (Space)`
              : "Keep this idea (Space)"
        }
        onChange={(e) => onChange({ id, ticked: e.target.checked })}
      />
      <div className="review-idea-body">
        <div className="review-head">
          {opened ? (
            <Field
              line
              field={title}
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
            className="btn ghost small"
            aria-expanded={opened}
            aria-label={`${opened ? "Close" : "Edit"}: ${idea.title}`}
            title={opened ? "Close the editing (E)" : "Edit (E)"}
            onClick={() => props.onOpen(id, !opened)}
          >
            {opened ? "Done" : "Edit"}
          </button>
        </div>
        <div className="row">
          {own && kinds.length > 0 && idea.place.kind === "new" && (
            <Select
              aria-label="Kind"
              value={idea.kind}
              onChange={(kind) => onChange({ id, kind })}
              options={["idea", ...kinds.map((k) => k.name)].map((kind) => ({
                value: kind,
                label: kindLabel(kind),
              }))}
            />
          )}
          <ToggleBar
            aria-label="Importance"
            options={IMPORTANCE}
            value={idea.importance ?? undefined}
            onChange={(importance) => onChange({ id, importance })}
          />
          {own && (
            <Select
              aria-label="Place"
              value={placeValue(idea.place)}
              onChange={(place) => onChange({ id, place: placeFrom(place) })}
              options={[
                { value: "new", label: "New note" },
                ...idea.candidates.map((path) => ({
                  value: `add_to:${path}`,
                  label: `Add to ${noteName(path)}`,
                })),
                ...idea.candidates.map((path) => ({
                  value: `covered:${path}`,
                  label: `Already in ${noteName(path)}`,
                })),
              ]}
            />
          )}
        </div>
        {from !== undefined && <p className="secondary">From {from}</p>}
        {!own && (
          <p className="review-reason">
            Repeats "{repeats}" from {repeatsFrom}. Saving adds this source to that idea.
          </p>
        )}
        {idea.stance && <p className="review-reason">{STANCES[idea.stance]}</p>}
        {doubt && (
          <p className="review-mark">
            <span className="badge warn">Doubtful</span>
            <span>{doubt}</span>
          </p>
        )}
        {goesTo && (
          <>
            <p className="review-mark">
              <span className="badge">{known ? "Already known" : "Changes a note"}</span>
              <span>
                {known ? `${goesTo} already says this. It gains this source.` : `Added to ${goesTo}.`}{" "}
                {idea.reason}
              </span>
            </p>
            <Gain review={props.review} idea={idea} name={goesTo} settled={props.settled} />
          </>
        )}
        {own && idea.place.kind === "new" && (
          <div className="row review-topic">
            <span className="review-label">Topic</span>
            <TopicField
              key={idea.topic}
              topic={idea.topic}
              topics={topics}
              onCommit={(topic) => onChange({ id, topic })}
            />
            {newTopic && (
              <>
                <span className="badge">New topic</span>
                <span className="secondary grow">{idea.topic_reason}</span>
                <button type="button" className="btn ghost small" onClick={() => onChange({ id, topic: "" })}>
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
                        <span className="secondary">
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
                      <span className="secondary">{KINDS[cite.kind]}:</span> {cite.text}
                      {cite.passage === null && <span className="secondary"> (no passage found)</span>}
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
                      <span className="secondary">{RELATION[link.relation]}</span> {noteName(link.note)}
                      <StrengthBars strength={link.strength} />
                    </li>
                  ))}
              </ul>
            )}
          </>
        )}
        {opened && !goesTo && idea.reason && <p className="review-reason">{idea.reason}</p>}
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
                  className="input"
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
        <div className="row">
          <Field
            line
            className="input review-words"
            label="In my words"
            placeholder="In my words (optional)"
            value={idea.words ?? ""}
            onCommit={(words) => onChange({ id, words })}
          />
          <button
            type="button"
            className="btn ghost small"
            aria-label={`Show in the source: ${idea.title}`}
            title="Show the passage (Enter)"
            onClick={() => props.onPassage(id)}
          >
            Show in the source
          </button>
        </div>
        {opened && idea.candidates.some((c) => !idea.links.some((l) => l.note === c)) && (
          <Select
            aria-label="Add a link"
            value=""
            onChange={(note) =>
              onChange({
                id,
                links: [...idea.links, { note, relation: "supports", strength: "medium", ticked: true }],
              })
            }
            options={[
              { value: "", label: "Add a link to…" },
              ...idea.candidates
                .filter((c) => !idea.links.some((l) => l.note === c))
                .map((c) => ({ value: c, label: noteName(c) })),
            ]}
          />
        )}
        {opened && idea.links.length > 0 && (
          <ul className="review-links" aria-label="Links">
            {idea.links.map((link, at) => {
              const change = (patch: Partial<typeof link>) =>
                onChange({ id, links: idea.links.map((l, i) => (i === at ? { ...l, ...patch } : l)) });
              const name = noteName(link.note);
              return (
                <li key={link.note}>
                  <label className="with-mark" title={link.note}>
                    <input
                      type="checkbox"
                      checked={link.ticked}
                      onChange={(e) => change({ ticked: e.target.checked })}
                    />
                    <span>{name}</span>
                  </label>
                  <Select
                    aria-label={`Relation to ${name}`}
                    value={link.relation}
                    onChange={(relation) => change({ relation: relation as typeof link.relation })}
                    options={RELATIONS}
                  />
                  <Select
                    aria-label={`Strength of the link to ${name}`}
                    value={link.strength}
                    onChange={(strength) => change({ strength: strength as Strength })}
                    options={STRENGTHS}
                  />
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </article>
  );
});
