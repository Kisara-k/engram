// What the second brain says about a topic or a question, or around a source: what the sources
// agree on, where they disagree, what only one says, what nothing backs, and what to do. The notes'
// part is there at once; the few sentences that join it follow when a model has written them.
import { LoaderCircle } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import {
  api,
  errorMessage,
  type About,
  type BriefIdea,
  type Briefing,
  type Entry,
  type ItemRef,
  type Sentence,
  type Standing,
} from "../../core/api";
import { useStore } from "../../core/store";
import { Chip, ErrorState, ImportanceChip, LoadingRows } from "../../design/ui";
import { EvidenceRow, StepRow } from "../actions/EntryRows";
import { plain } from "../../core/text";
import { askedFor, basis, keepAsked } from "./state";
import "../pages/pages.css";
import "./briefing.css";
import { toast } from "../../theme-kit/ui/toast";

const open = (path: string, anchor?: string) => void useStore.getState().open(path, { anchor });

function Refs(props: { items: ItemRef[]; kind: "idea" | "source" | "question" }) {
  return props.items.map((item) => (
    <Chip key={item.path} kind={props.kind} onClick={() => open(item.path)}>
      {item.name}
    </Chip>
  ));
}

function Part(props: { title: string; children: ReactNode }) {
  return (
    <section aria-label={props.title}>
      <h3 className="section-label">{props.title}</h3>
      {props.children}
    </section>
  );
}

function Steps(props: { title: string; entries: Entry[]; total?: number }) {
  if (props.entries.length === 0) return null;
  const more = (props.total ?? 0) - props.entries.length;
  return (
    <Part title={props.title}>
      <ul className="entry-list">
        {props.entries.map((entry) => (
          <StepRow key={`${entry.path}:${entry.line}`} entry={entry} idea />
        ))}
      </ul>
      {more > 0 && <p className="hint">And {more} more in Action steps.</p>}
    </Part>
  );
}

function Claim(props: { claim: BriefIdea }) {
  const c = props.claim;
  return (
    <li>
      <div className="brief-title">
        <button type="button" className="brief-link" onClick={() => open(c.idea.path)}>
          {c.idea.name}
        </button>
        {c.important && <ImportanceChip importance="high" />}
        {c.standing === "agreed" && <span className="secondary">{c.independent} independent sources</span>}
        <Refs items={c.sources} kind="source" />
      </div>
      <p className="secondary">{c.line}</p>
      {c.with.length > 0 && (
        <div className="brief-title">
          <span className="secondary">Also said by</span>
          <Refs items={c.with} kind="idea" />
        </div>
      )}
      {c.lacks && <p className="hint">{c.lacks}</p>}
    </li>
  );
}

function Claims(props: { briefing: Briefing; standing: Standing }) {
  const held = props.briefing.ideas.filter((i) => i.standing === props.standing);
  const more = props.briefing.more[props.standing];
  if (held.length === 0) return null;
  return (
    <>
      <ul className="brief-ideas">
        {held.map((claim) => (
          <Claim key={claim.idea.path} claim={claim} />
        ))}
      </ul>
      {more > 0 && <p className="hint">And {more} more.</p>}
    </>
  );
}

function Shown(props: { briefing: Briefing; source: boolean }) {
  const b = props.briefing;
  const has = (standing: Standing) => b.ideas.some((i) => i.standing === standing);
  return (
    <>
      {b.ideas.length > 0 && (
        <Part title="Sources agree">
          {has("agreed") ? (
            <Claims briefing={b} standing="agreed" />
          ) : (
            <p className="secondary">No two sources are known to say the same here.</p>
          )}
        </Part>
      )}
      {b.contradictions.length > 0 && (
        <Part title="Sources disagree">
          <ul className="brief-ideas">
            {b.contradictions.map((c) => (
              <li key={`${c.from.path}>${c.to.path}`} className="brief-title">
                <Refs items={[c.from]} kind="idea" />
                <Refs items={c.from_sources} kind="source" />
                <span className="secondary">contradicts</span>
                <Refs items={[c.to]} kind="idea" />
                <Refs items={c.to_sources} kind="source" />
              </li>
            ))}
          </ul>
        </Part>
      )}
      {has("single") && (
        <Part title={props.source ? "Only this source says" : "Only one source says"}>
          <Claims briefing={b} standing="single" />
        </Part>
      )}
      {(has("weak") || b.questions.length > 0) && (
        <Part title="Missing or weakly supported">
          <Claims briefing={b} standing="weak" />
          {b.questions.length > 0 && (
            <div className="brief-title">
              <span className="secondary">Still open</span>
              <Refs items={b.questions} kind="question" />
            </div>
          )}
        </Part>
      )}
      <Steps title="Planned" entries={b.planned} />
      <Steps title="What to do" entries={b.steps} total={b.steps_total} />
      <Steps title="Done" entries={b.done} />
      {b.evidence.length > 0 && (
        <Part title="Evidence">
          <ul className="entry-list">
            {b.evidence.map((entry) => (
              <EvidenceRow key={`${entry.path}:${entry.line}`} entry={entry} idea />
            ))}
          </ul>
        </Part>
      )}
      {b.passages.length > 0 && (
        <Part title="From the sources">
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
        </Part>
      )}
    </>
  );
}

/** The joined text. It is written once for what it rests on and again only when asked. */
function InShort(props: { id: string; briefing: Briefing; onText: (text: Sentence[]) => void }) {
  const { id, briefing, onText } = props;
  const [text, setText] = useState(() => askedFor(id).text);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const latest = useRef(briefing);
  latest.current = briefing;
  const alive = useRef(true);

  const write = useCallback(async () => {
    const from = latest.current;
    setBusy(true);
    setProblem(null);
    try {
      const sentences = await api.briefingWrite(from.title, from.paths);
      const written = { sentences, from: basis(from) };
      keepAsked(id, { text: written });
      if (alive.current) setText(written);
    } catch (e) {
      if (alive.current) setProblem(errorMessage(e));
    }
    if (alive.current) setBusy(false);
  }, [id]);

  useEffect(() => {
    alive.current = true;
    if (!askedFor(id).text) void write();
    return () => {
      alive.current = false;
    };
  }, [id, write]);

  const sentences = text?.sentences;
  useEffect(() => onText(sentences ?? []), [sentences, onText]);

  return (
    <Part title="In short">
      {busy ? (
        <LoadingRows shape="text" label="Writing it together" />
      ) : problem ? (
        <p className="hint">
          The parts below are not joined into a text: {problem}{" "}
          <button type="button" className="btn ghost small" onClick={() => void write()}>
            Try again
          </button>
        </p>
      ) : text && text.sentences.length === 0 ? (
        <p className="hint">
          No text was written that keeps to your ideas. The parts below stand as they are.
        </p>
      ) : (
        text?.sentences.map((s, i) => (
          <div key={i} className="brief-sentence">
            <p>{s.text}</p>
            <div className="brief-title">
              <Refs items={s.ideas} kind="idea" />
            </div>
          </div>
        ))
      )}
      {text && !busy && text.from !== basis(briefing) && (
        <p className="hint">
          Your notes have changed since this was written.{" "}
          <button type="button" className="btn ghost small" onClick={() => void write()}>
            Write again
          </button>
        </p>
      )}
    </Part>
  );
}

export function BriefingView(props: { topic?: string; question?: string; source?: string }) {
  const { topic, question = "", source } = props;
  const revision = useStore((s) => s.revision);
  const [briefing, setBriefing] = useState<Briefing | null>(null);
  /** All that bears on it is found; a question is first answered by its words alone. */
  const [whole, setWhole] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [text, setText] = useState<Sentence[]>([]);
  const [keeping, setKeeping] = useState(false);
  const turn = useRef(0);
  const searching = useRef(false);

  const about = useCallback((): About => {
    if (topic) return { topic };
    return source ? { source } : { question };
  }, [topic, question, source]);
  const id = JSON.stringify(about());

  const load = useCallback(async () => {
    // A question being looked up is not started again because a note was saved meanwhile.
    if (searching.current) return;
    const mine = ++turn.current;
    const here = () => mine === turn.current;
    const what = about();
    let first: Briefing | null = null;
    try {
      let found: Briefing;
      const { picked } = askedFor(id);
      if (!("question" in what)) found = await api.briefing(what);
      else if (picked) {
        // What was said and found outside the ideas stays when the notes are read again.
        const { said, passages } = picked;
        found = { ...(await api.briefing(what, { ideas: picked.paths })), said, passages };
      } else {
        searching.current = true;
        first = await api.briefing(what, { words: true });
        if (here() && first.ideas.length > 0) setBriefing(first);
        found = await api.briefing(what);
        keepAsked(id, { picked: { paths: found.paths, said: found.said, passages: found.passages } });
      }
      if (!here()) return;
      setBriefing(found);
      setWhole(true);
      setProblem(null);
    } catch (e) {
      if (!here()) return;
      if (first && first.ideas.length > 0) {
        setBriefing({
          ...first,
          said: `Your ideas were looked up by shared words only: ${errorMessage(e)}`,
        });
        setWhole(true);
      } else setProblem(errorMessage(e));
    } finally {
      if (here()) searching.current = false;
    }
  }, [about, id]);

  useEffect(() => {
    void load();
  }, [load, revision]);
  useEffect(
    () => () => {
      turn.current++;
      searching.current = false;
    },
    [],
  );

  const keep = async () => {
    if (!briefing) return;
    const { refresh, fail } = useStore.getState();
    setKeeping(true);
    try {
      const path = await api.briefingKeep(about(), briefing.paths, text);
      toast("Kept as a note.", "success", { action: { label: "Open", run: () => open(path) } });
      await refresh();
    } catch (e) {
      fail(e);
    }
    setKeeping(false);
  };

  const nothing = briefing && briefing.ideas.length === 0 && briefing.passages.length === 0 && !briefing.said;
  const name = source ? (briefing?.title ?? source.replace(/^.*\/|\.md$/g, "")) : (topic ?? question);
  const title = topic ? `Briefing: ${topic}` : source ? `How "${name}" fits with the rest` : question;

  return (
    <div className="main single">
      <section className="panel card flush" aria-label="Briefing">
        <div className="page">
          <div className="page-inner brief">
            <div className="page-head">
              <h2>{title}</h2>
              {briefing?.said && <p role="status">{briefing.said}</p>}
              {briefing && whole && !nothing && (
                <div className="brief-actions">
                  {briefing.kept ? (
                    <button type="button" className="btn small" onClick={() => open(briefing.kept!.path)}>
                      Open the kept note
                    </button>
                  ) : (
                    briefing.paths.length > 0 && (
                      <button
                        type="button"
                        className="btn small"
                        disabled={keeping}
                        onClick={() => void keep()}
                      >
                        Keep as a note
                      </button>
                    )
                  )}
                  <button
                    type="button"
                    className="btn small"
                    onClick={() => void useStore.getState().ask(`About "${name}", from my ideas: `)}
                  >
                    Ask further
                  </button>
                </div>
              )}
              {briefing && !whole && !problem && (
                <p className="secondary line" role="status">
                  <LoaderCircle className="spin" aria-hidden />
                  Found by its words. Looking for more by meaning.
                </p>
              )}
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
                {question && !topic && !source ? "Looking through your ideas" : "Putting it together"}
              </p>
            ) : nothing ? (
              <p className="secondary">
                {source
                  ? "No ideas were kept from this source."
                  : "Nothing in your second brain is about this yet."}
              </p>
            ) : (
              <>
                {whole && briefing.ideas.length > 1 && (
                  <InShort key={id} id={id} briefing={briefing} onText={setText} />
                )}
                <Shown briefing={briefing} source={source !== undefined} />
              </>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
