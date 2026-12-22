// Ask: questions answered from the vault's notes, with the notes used listed under each answer.
import { ArrowUp, FilePlus2, LoaderCircle, MessagesSquare, Square, TriangleAlert } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { api, errorKind, errorMessage, events, subscribe, type Answer } from "../../core/api";
import { useStore } from "../../core/store";
import { Markdown } from "../../design/Markdown";
import { Empty, KindDot } from "../../design/ui";
import { ASSISTANT, openModels, useTaskProblem } from "../models/state";

interface Turn {
  id: string;
  question: string;
  answer: string;
  sources: Answer["sources"];
  state: "streaming" | "done" | "error";
  saved?: string;
}
// Kept outside the component so the thread survives switching views.
const useAsk = create<{ turns: Turn[] }>(() => ({ turns: [] }));
const update = (id: string, change: (t: Turn) => Turn) =>
  useAsk.setState((s) => ({ turns: s.turns.map((t) => (t.id === id ? change(t) : t)) }));

const STARTERS = [
  "What are the main ideas in my notes about learning?",
  "Which notes disagree with each other?",
  "Summarise what I know about attention.",
];

export function AskView() {
  const turns = useAsk((s) => s.turns);
  const problem = useTaskProblem(ASSISTANT);
  const aiReady = problem === null;
  const notes = useStore((s) => s.listing.notes.length);
  const { open, fail, toast, refresh } = useStore.getState();
  const [draft, setDraft] = useState("");
  const end = useRef<HTMLDivElement>(null);
  const busy = turns.some((t) => t.state === "streaming");

  useEffect(
    () => subscribe(events.askDelta((e) => update(e.id, (t) => ({ ...t, answer: t.answer + e.text })))),
    [],
  );
  useEffect(() => {
    // Braces matter: newer WebView2 returns a promise from scrollIntoView, which is not a cleanup.
    end.current?.scrollIntoView({ block: "end" });
  }, [turns]);

  const ask = async (question: string) => {
    const q = question.trim();
    if (!q || busy) return;
    const id = `ask-${Date.now()}`;
    const history = useAsk
      .getState()
      .turns.filter((t) => t.state === "done")
      .map((t) => [t.question, t.answer] as [string, string]);
    useAsk.setState((s) => ({
      turns: [...s.turns, { id, question: q, answer: "", sources: [], state: "streaming" }],
    }));
    setDraft("");
    try {
      const result = await api.ask(id, q, history);
      update(id, (t) => ({ ...t, answer: result.answer, sources: result.sources, state: "done" }));
    } catch (e) {
      const stopped = errorKind(e) === "cancelled";
      update(id, (t) => ({
        ...t,
        state: stopped && t.answer ? "done" : "error",
        answer: stopped ? t.answer || "Stopped." : errorMessage(e),
      }));
    }
  };

  const save = async (turn: Turn) => {
    try {
      const sources = turn.sources.map((s) => `- [[${s.name}]]`).join("\n");
      const content = `---\ntype: note\ntags: [answer]\n---\n> ${turn.question}\n\n${turn.answer.trim()}\n\n## Notes used\n${sources}\n`;
      const path = await api.create("Inbox", turn.question.slice(0, 80), { content });
      await refresh();
      update(turn.id, (t) => ({ ...t, saved: path }));
      toast("Saved the answer to Inbox.", "ok");
    } catch (e) {
      fail(e);
    }
  };

  return (
    <div className="main single">
      <section className="panel glass ask-layout" aria-label="Ask">
        <div className="ask-scroll">
          <div className="ask-inner thread">
            {turns.length === 0 && (
              <Empty icon={<MessagesSquare aria-hidden />} title="Ask your notes">
                <p>
                  Answers come from the {notes.toLocaleString()} notes in this vault and name the notes they
                  used. Useful answers can be saved as a note.
                </p>
                {!problem ? (
                  <div className="row wrap" style={{ justifyContent: "center", marginTop: 6 }}>
                    {STARTERS.map((q) => (
                      <button key={q} type="button" className="chip" onClick={() => void ask(q)}>
                        {q}
                      </button>
                    ))}
                  </div>
                ) : (
                  <>
                    <p role="status">{problem}</p>
                    <button type="button" className="soft-button" onClick={openModels}>
                      Open Settings on Models
                    </button>
                  </>
                )}
              </Empty>
            )}
            {turns.map((turn) => (
              <div key={turn.id} className="stack">
                <div className="question">{turn.question}</div>
                <div className="answer">
                  {turn.state === "error" ? (
                    <div className="banner error" style={{ margin: 0 }} role="alert">
                      <TriangleAlert aria-hidden />
                      <span>{turn.answer}</span>
                    </div>
                  ) : turn.answer ? (
                    <div className="reader">
                      <Markdown text={turn.answer} from="Inbox/answer.md" />
                    </div>
                  ) : (
                    <span className="row muted">
                      <LoaderCircle className="spin" aria-hidden /> Reading your notes
                    </span>
                  )}
                  {turn.state === "done" && (
                    <div className="idea-foot">
                      {turn.sources.map((s) => (
                        <button key={s.path} type="button" className="chip" onClick={() => open(s.path)}>
                          <KindDot kind={s.kind} /> {s.name}
                        </button>
                      ))}
                      {turn.sources.length === 0 && (
                        <span className="hint">No note matched this question.</span>
                      )}
                      <span className="grow" />
                      {turn.saved ? (
                        <button
                          type="button"
                          className="quiet-button small"
                          onClick={() => open(turn.saved!)}
                        >
                          Open saved note
                        </button>
                      ) : (
                        <button type="button" className="quiet-button small" onClick={() => void save(turn)}>
                          <FilePlus2 aria-hidden /> Save as note
                        </button>
                      )}
                    </div>
                  )}
                </div>
              </div>
            ))}
            <div ref={end} />
          </div>
        </div>
        <div className="ask-foot">
          <div className="ask-inner">
            <div className="ask-box glass">
              <textarea
                rows={1}
                value={draft}
                aria-label="Question"
                placeholder={problem ?? "Ask something your notes can answer"}
                disabled={!aiReady}
                onChange={(e) => setDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault();
                    void ask(draft);
                  }
                }}
              />
              {turns.length > 0 && !busy && (
                <button
                  type="button"
                  className="quiet-button small"
                  onClick={() => useAsk.setState({ turns: [] })}
                >
                  Clear
                </button>
              )}
              {busy ? (
                <button
                  type="button"
                  className="icon-button"
                  aria-label="Stop"
                  title="Stop"
                  onClick={() => void api.askCancel(turns[turns.length - 1].id)}
                >
                  <Square aria-hidden />
                </button>
              ) : (
                <button
                  type="button"
                  className="icon-button"
                  aria-pressed="true"
                  aria-label="Ask"
                  title="Ask (Enter)"
                  disabled={!draft.trim() || !aiReady}
                  onClick={() => void ask(draft)}
                >
                  <ArrowUp aria-hidden />
                </button>
              )}
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
