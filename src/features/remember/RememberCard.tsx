// A few questions about ideas the owner chose to keep in mind, on Home: one at a time, at most
// three a day, then nothing until tomorrow. It counts nothing and says nothing about what waits.
import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage, type Recall, type RecallIdea, type RecallOutcome } from "../../core/api";
import { useStore } from "../../core/store";
import { Markdown } from "../../design/Markdown";
import { ErrorState, KindDot, Menu, PromptDialog } from "../../design/ui";
import { MarkdownInput } from "../notes/editor";
import { keepInMind } from "./keep";
import "./remember.css";
import { toast } from "../../theme-kit/ui/toast";
import { undoWith } from "../history/undo";

const TITLE = "Keep in mind";

function Idea(props: { idea: RecallIdea }) {
  const { item, text, source, passage } = props.idea;
  const { open } = useStore.getState();
  return (
    <div className="remember-idea">
      <button type="button" className="remember-name with-mark" onClick={() => void open(item.path)}>
        <KindDot kind={item.kind} />
        <span>{item.name}</span>
      </button>
      {text && <Markdown text={text} from={item.path} embedded />}
      {passage?.path ? (
        <button
          type="button"
          className="btn ghost small remember-passage"
          title={source ? `Read the passage in ${source.name}` : undefined}
          onClick={() => void open(passage.path!, { anchor: passage.anchor })}
        >
          {passage.label && passage.label !== "passage" ? passage.label : "Read the passage"}
        </button>
      ) : (
        source && (
          <button
            type="button"
            className="btn ghost small remember-passage"
            onClick={() => void open(source.path)}
          >
            {source.name}
          </button>
        )
      )}
    </div>
  );
}

/** Keys meant for a field, a button that has the focus, or another part of the window are left alone. */
function forCard(e: KeyboardEvent, card: HTMLElement | null) {
  const at = e.target instanceof HTMLElement ? e.target : null;
  if (!card || !at || e.repeat || e.defaultPrevented) return false;
  if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return false;
  if (at !== document.body && !card.contains(at)) return false;
  if (document.querySelector('[role="dialog"], [role="menu"]')) return false;
  if (at.isContentEditable || at.closest("input, textarea, [contenteditable]")) return false;
  return !(e.key === " " && at.closest("button, a"));
}

export function RememberCard() {
  const revision = useStore((s) => s.revision);
  const [recall, setRecall] = useState<Recall | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [shown, setShown] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState<false | "answer" | "question">(false);
  const [writing, setWriting] = useState(false);
  const card = useRef<HTMLElement>(null);
  const main = useRef<HTMLDivElement>(null);
  /** The question on screen; the same one again keeps what was typed and shown. */
  const up = useRef<string | null>(null);
  const ticket = useRef(0);

  const take = useCallback((next: Recall | null) => {
    const key = next && `${next.ideas[0]?.item.path}\n${next.question}`;
    if (key !== up.current) {
      up.current = key;
      setShown(false);
      setTyped("");
    }
    setRecall(next);
    setError(null);
  }, []);

  useEffect(() => {
    let live = true;
    const mine = ++ticket.current;
    api.rememberNext().then(
      (next) => live && mine === ticket.current && take(next),
      (e) => live && mine === ticket.current && setError(errorMessage(e)),
    );
    return () => {
      live = false;
    };
  }, [revision, attempt, take]);

  const path = recall?.ideas[0]?.item.path;
  const run = async (kind: "answer" | "question", work: (path: string) => Promise<Recall | null>) => {
    if (!path || busy) return;
    const mine = ++ticket.current;
    setBusy(kind);
    try {
      const next = await work(path);
      if (mine === ticket.current) take(next);
      main.current?.focus();
    } catch (e) {
      useStore.getState().fail(e);
    }
    setBusy(false);
  };
  const answer = (outcome: RecallOutcome) => void run("answer", (idea) => api.rememberAnswer(idea, outcome));
  const ask = (text: string | null) => run("question", (idea) => api.rememberQuestion(idea, text));
  const show = () => {
    setShown(true);
    // The button that had the focus is gone.
    main.current?.focus();
  };
  const stop = async () => {
    if (!path || !recall || busy) return;
    const { name } = recall.ideas[0].item;
    if (await keepInMind(path, false))
      toast(`"${name}" is no longer asked about.`, "success", {
        undo: undoWith(() => keepInMind(path, true)),
      });
  };

  // The newest of what the keys do, for a listener that is added once.
  const onKey = useRef<(e: KeyboardEvent) => void>(() => {});
  useEffect(() => {
    onKey.current = (e) => {
      if (!recall || busy || !forCard(e, card.current)) return;
      if (!shown && e.key === " ") show();
      else if (shown && e.key === "1") answer("had_it");
      else if (shown && e.key === "2") answer("not_quite");
      else return;
      e.preventDefault();
    };
  });
  useEffect(() => {
    const listen = (e: KeyboardEvent) => onKey.current(e);
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, []);

  if (error)
    return (
      <section className="home-section" aria-label={TITLE}>
        <ErrorState
          title="The question for today could not be loaded."
          reason={error}
          actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }]}
        />
      </section>
    );
  if (!recall || !path) return null;

  return (
    <section className="home-section remember" aria-label={TITLE} ref={card}>
      <h3 className="section-label">{TITLE}</h3>
      <div className="remember-main" ref={main} tabIndex={-1}>
        <p className="remember-question" aria-live="polite">
          {busy === "question" ? "Thinking of another question" : recall.question}
        </p>
        {(!shown || typed.trim()) && (
          <MarkdownInput
            className="input-box"
            label="Your answer"
            placeholder="Think, or write it down if you like"
            value={typed}
            onChange={setTyped}
            onSubmit={() => !shown && show()}
            disabled={busy !== false}
          />
        )}
        {shown && recall.ideas.map((idea) => <Idea key={idea.item.path} idea={idea} />)}
      </div>
      <div className="remember-actions">
        {shown ? (
          <>
            <button
              type="button"
              className="btn"
              title="Key 1"
              aria-keyshortcuts="1"
              disabled={busy !== false}
              onClick={() => answer("had_it")}
            >
              Had it
            </button>
            <button
              type="button"
              className="btn"
              title="Key 2"
              aria-keyshortcuts="2"
              disabled={busy !== false}
              onClick={() => answer("not_quite")}
            >
              Not quite
            </button>
          </>
        ) : (
          <button
            type="button"
            className="btn"
            title="Space"
            aria-keyshortcuts="Space"
            disabled={busy !== false}
            onClick={show}
          >
            Show
          </button>
        )}
        <button
          type="button"
          className="btn ghost"
          disabled={busy !== false}
          onClick={() => answer("not_now")}
        >
          Not now
        </button>
        <Menu
          label="More about this question"
          disabled={busy !== false}
          items={[
            { label: "Bad question, ask another", onSelect: () => void ask(null) },
            { label: "Write the question myself", onSelect: () => setWriting(true) },
            { label: "Stop asking", onSelect: () => void stop() },
          ]}
        />
      </div>
      {writing && (
        <PromptDialog
          title="Write the question"
          label="Question"
          initial={recall.question}
          action="Save"
          onSubmit={(text) => ask(text)}
          onClose={() => setWriting(false)}
        />
      )}
    </section>
  );
}
