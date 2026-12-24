// What the second brain says about a topic or a question: the main ideas, what to do, what was
// planned and done, what is open, what contradicts and what it rests on.
import { LoaderCircle } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage, type Briefing, type Entry, type ItemRef } from "../../core/api";
import { useStore } from "../../core/store";
import { Chip, ErrorState, ImportanceChip } from "../../design/ui";
import { EvidenceRow, KINDS, StepRow } from "../actions/EntryRows";
import { plain } from "../../app/find";
import "../pages/pages.css";
import "./briefing.css";

const open = (path: string, anchor?: string) => void useStore.getState().open(path, { anchor });

function Refs(props: { items: ItemRef[]; kind: "idea" | "source" | "question" }) {
  return props.items.map((item) => (
    <Chip key={item.path} kind={props.kind} onClick={() => open(item.path)}>
      {item.name}
    </Chip>
  ));
}

function Steps(props: { title: string; entries: Entry[]; total?: number }) {
  if (props.entries.length === 0) return null;
  const more = (props.total ?? 0) - props.entries.length;
  return (
    <section>
      <h3 className="section-label">{props.title}</h3>
      <ul className="entry-list">
        {props.entries.map((entry) => (
          <StepRow key={`${entry.path}:${entry.line}`} entry={entry} idea />
        ))}
      </ul>
      {more > 0 && <p className="hint">And {more} more in Action steps.</p>}
    </section>
  );
}

function Shown(props: { briefing: Briefing }) {
  const b = props.briefing;
  const more = b.ideas_total - b.ideas.length;
  return (
    <>
      {b.ideas.length > 0 && (
        <section>
          <h3 className="section-label">Main ideas</h3>
          <ul className="brief-ideas">
            {b.ideas.map((found) => (
              <li key={found.idea.path}>
                <div className="brief-title">
                  <button type="button" className="brief-link" onClick={() => open(found.idea.path)}>
                    {found.idea.name}
                  </button>
                  {found.important && <ImportanceChip importance="high" />}
                  <Refs items={found.sources} kind="source" />
                </div>
                <p className="secondary">{found.line}</p>
              </li>
            ))}
          </ul>
          {more > 0 && <p className="hint">And {more} more ideas.</p>}
        </section>
      )}
      <Steps title="Do next" entries={b.steps} total={b.steps_total} />
      <Steps title="Planned" entries={b.planned} />
      <Steps title="Done" entries={b.done} />
      {b.questions.length > 0 && (
        <section>
          <h3 className="section-label">Open questions</h3>
          <div className="row">
            <Refs items={b.questions} kind="question" />
          </div>
        </section>
      )}
      {b.contradictions.length > 0 && (
        <section>
          <h3 className="section-label">Contradictions</h3>
          <ul className="brief-ideas">
            {b.contradictions.map((c) => (
              <li key={`${c.from.path}>${c.to.path}`} className="row">
                <Refs items={[c.from]} kind="idea" />
                <span className="secondary">contradicts</span>
                <Refs items={[c.to]} kind="idea" />
                <Refs items={c.sources} kind="source" />
              </li>
            ))}
          </ul>
        </section>
      )}
      {Object.entries(KINDS).map(([kind, label]) => {
        const held = b.evidence.filter((e) => e.kind === kind);
        return (
          held.length > 0 && (
            <section key={kind}>
              <h3 className="section-label">Evidence: {label.toLowerCase()}</h3>
              <ul className="entry-list">
                {held.map((entry) => (
                  <EvidenceRow key={`${entry.path}:${entry.line}`} entry={entry} idea />
                ))}
              </ul>
            </section>
          )
        );
      })}
      {b.passages.length > 0 && (
        <section>
          <h3 className="section-label">From the sources</h3>
          <ul className="brief-ideas">
            {b.passages.map((hit) => (
              <li key={`${hit.path}${hit.block}`}>
                <button
                  type="button"
                  className="brief-link"
                  onClick={() => open(hit.path, hit.block ? `^${hit.block}` : undefined)}
                >
                  {hit.name}
                </button>
                <p className="secondary">{plain(hit.snippet)}</p>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

export function BriefingView(props: { topic?: string; question?: string }) {
  const { topic, question } = props;
  const revision = useStore((s) => s.revision);
  const [briefing, setBriefing] = useState<Briefing | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  // The ideas a question found, so that a change to the notes is read again without asking.
  const picked = useRef<string[] | undefined>(undefined);
  const asked = useRef(0);

  const load = useCallback(async () => {
    const turn = ++asked.current;
    try {
      const found = await api.briefing(topic ? { topic } : { question, ideas: picked.current });
      if (turn !== asked.current) return;
      if (!topic) {
        picked.current = found.paths.length > 0 ? found.paths : undefined;
        // What was said and found outside the ideas stays when the notes are read again.
        setBriefing((old) =>
          old && found.said === null ? { ...found, said: old.said, passages: old.passages } : found,
        );
      } else setBriefing(found);
      setProblem(null);
    } catch (e) {
      if (turn === asked.current) setProblem(errorMessage(e));
    }
  }, [topic, question]);

  useEffect(() => {
    void load();
  }, [load, revision]);

  const nothing = briefing && briefing.ideas.length === 0 && briefing.passages.length === 0 && !briefing.said;

  return (
    <div className="main single">
      <section className="panel glass" aria-label="Briefing">
        <div className="page">
          <div className="page-inner brief">
            <div className="page-head">
              <h2>{topic ? `Briefing: ${topic}` : question}</h2>
              {briefing?.said && <p role="status">{briefing.said}</p>}
            </div>
            {problem ? (
              <ErrorState
                title="The briefing cannot be shown."
                reason={problem}
                actions={[{ label: "Try again", onClick: () => void load() }]}
              />
            ) : !briefing ? (
              <p className="secondary line" role="status">
                <LoaderCircle className="spin" aria-hidden />
                {topic ? "Putting it together" : "Looking through your ideas"}
              </p>
            ) : nothing ? (
              <p className="secondary">Nothing in your second brain is about this yet.</p>
            ) : (
              <Shown briefing={briefing} />
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
