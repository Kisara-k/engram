// Home: what needs the owner, what the second brain took in, and a line to jot something down.
// A section shows only when it has something.
import { type ReactNode, useEffect, useState } from "react";
import { api, events, type Home, type Learned, subscribe } from "../../core/api";
import { errorMessage } from "../../core/api/app";
import { useStore } from "../../core/store";
import { EmptyState, ErrorState, KindDot, LoadingRows, RevealGroup } from "../../design/ui";
import { DecisionsDue } from "../decide/DecisionsDue";
import { ConflictDialog } from "../history/ConflictDialog";
import { learnedParts, when } from "../history/text";
import { useUndoRequests } from "../history/useUndoRequests";
import { MarkdownInput } from "../notes/editor";
import { RememberCard } from "../remember/RememberCard";
import "./home.css";

function Section(props: { title: string; first?: boolean; children: ReactNode }) {
  return (
    <section className={props.first ? "home-section home-first" : "home-section"} aria-label={props.title}>
      <h3 className="section-label">{props.title}</h3>
      <ul>{props.children}</ul>
    </section>
  );
}

const open = (path: string) => void useStore.getState().open(path);

function Capture() {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const add = async (value: string) => {
    const { flushAll, refresh, toast, fail } = useStore.getState();
    setBusy(true);
    try {
      // Today's entry may be open beside Home; what is typed there is written first.
      await flushAll();
      const path = await api.journalAdd(value);
      setText("");
      await refresh();
      toast("Added to today's journal.", "ok", { label: "Open", run: () => open(path) });
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <MarkdownInput
      className="capture input-box"
      label="Jot something down"
      placeholder="Jot something down"
      value={text}
      onChange={setText}
      onSubmit={(value) => void add(value)}
      disabled={busy}
    />
  );
}

export function HomeView() {
  const revision = useStore((s) => s.revision);
  const [home, setHome] = useState<Home | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const undo = useUndoRequests(() => void useStore.getState().refresh());
  const today = new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });

  // A request that finishes while Home is open shows up without leaving the screen.
  useEffect(() => {
    const again = () => setAttempt((n) => n + 1);
    const stops = [subscribe(events.requestsChanged(again)), subscribe(events.historyChanged(again))];
    return () => stops.forEach((stop) => stop());
  }, []);

  useEffect(() => {
    let live = true;
    api
      .knowledgeHome()
      .then((found) => {
        if (!live) return;
        setHome(found);
        setError(null);
      })
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [revision, attempt]);

  const learnedRow = (entry: Learned, i: number) => (
    <li key={entry.request}>
      <RevealGroup className="home-row">
        <div className="home-main">
          {entry.source ? (
            <button type="button" className="home-title-link" onClick={() => open(entry.source!.path)}>
              {entry.source.name}
            </button>
          ) : (
            <span className="home-title-link">{entry.title}</span>
          )}
          <span className="secondary">{learnedParts(entry)}</span>
        </div>
        <span className="faint">{when(new Date(entry.when).toISOString())}</span>
        <button
          type="button"
          className={`btn ghost small${i === 0 ? "" : " reveal"}`}
          disabled={undo.busy}
          aria-label={`Undo ${entry.source?.name ?? entry.title}`}
          onClick={() => void undo.undo([entry.request])}
        >
          Undo
        </button>
      </RevealGroup>
    </li>
  );

  return (
    <div className="main single">
      <section className="panel glass home" aria-label="Home">
        <div className="home-column">
          <header>
            <p className="secondary">{today}</p>
            <h2 className="home-title">Home</h2>
          </header>
          {error ? (
            <ErrorState
              title="Home could not be loaded."
              reason={error}
              actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }]}
            />
          ) : !home ? (
            <LoadingRows />
          ) : (
            <>
              {home.waiting.length > 0 && (
                <Section title="Waiting for you" first>
                  {home.waiting.map((item, i) => (
                    <li key={item.request} className="home-row">
                      <span className="home-main">
                        <span className="home-title-link">{item.title}</span>
                        {item.ideas !== null && (
                          <span className="secondary">
                            {item.ideas} {item.ideas === 1 ? "idea" : "ideas"} to review
                          </span>
                        )}
                      </span>
                      <button
                        type="button"
                        className={i === 0 ? "btn primary small" : "btn small"}
                        onClick={() => {
                          const { openReview, go } = useStore.getState();
                          if (item.review !== null) void openReview(item.review);
                          else void go({ at: "assistant" });
                        }}
                      >
                        {item.what === "review" ? "Review" : "Answer"}
                      </button>
                    </li>
                  ))}
                </Section>
              )}
              {home.learned.length > 0 && (
                <Section title="Learned lately" first={home.waiting.length === 0}>
                  {home.learned.map(learnedRow)}
                </Section>
              )}
              {home.learned.length === 0 && home.waiting.length === 0 && (
                <EmptyState
                  action={{
                    label: "Add a source",
                    primary: true,
                    onClick: () => void useStore.getState().go({ at: "add_source" }),
                  }}
                >
                  What your second brain takes in will show here.
                </EmptyState>
              )}
              <DecisionsDue />
              <RememberCard />
              {home.revisit.length > 0 && (
                <Section title="Worth revisiting">
                  {home.revisit.map((idea) => (
                    <li key={idea.path}>
                      <button type="button" className="home-row home-link" onClick={() => open(idea.path)}>
                        <KindDot kind={idea.kind} />
                        <span>{idea.name}</span>
                        {idea.source && <span className="secondary">{idea.source.name}</span>}
                      </button>
                    </li>
                  ))}
                </Section>
              )}
              {home.open_questions.length > 0 && (
                <Section title="Open questions">
                  {home.open_questions.map((question) => (
                    <li key={question.path}>
                      <button
                        type="button"
                        className="home-row home-link"
                        onClick={() => open(question.path)}
                      >
                        <KindDot kind={question.kind} />
                        <span>{question.name}</span>
                      </button>
                    </li>
                  ))}
                </Section>
              )}
            </>
          )}
          <Capture />
        </div>
      </section>
      {undo.conflict && (
        <ConflictDialog
          conflict={undo.conflict}
          onKeep={(keep) => void undo.keep(keep)}
          onClose={undo.close}
        />
      )}
    </div>
  );
}
