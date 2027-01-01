// Home: what needs the owner, then what they are doing, then what they know, and a line to jot
// something down. A section shows only when it has something.
import { useEffect, useRef, useState } from "react";
import { api, type Entry, events, type Home, type Learned, subscribe } from "../../core/api";
import { errorMessage } from "../../core/api/app";
import { useStore } from "../../core/store";
import { EmptyState, ErrorState, KindDot, LoadingRows, RevealGroup } from "../../design/ui";
import { DecisionsDue } from "../decide/DecisionsDue";
import { ConflictDialog } from "../history/ConflictDialog";
import { learnedParts, when } from "../history/text";
import { useUndoRequests } from "../history/useUndoRequests";
import { MarkdownInput } from "../notes/editor";
import { RememberCard } from "../remember/RememberCard";
import { ContinueReading, useReading } from "./ContinueReading";
import { HomeSection } from "./HomeSection";
import { Trying } from "./Trying";
import { WorthRevisiting } from "./WorthRevisiting";
import "./home.css";
import { toast } from "../../theme-kit/ui/toast";
import { UndoButton } from "../../theme-kit/ui/UndoButton";

/** How many entries of a list Home shows before the rest is asked for. */
const KEEP = 3;

const open = (path: string) => void useStore.getState().open(path);

function Capture() {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const add = async (value: string) => {
    const { flushAll, refresh, fail } = useStore.getState();
    setBusy(true);
    try {
      // Today's entry may be open beside Home; what is typed there is written first.
      await flushAll();
      const path = await api.journalAdd(value);
      setText("");
      await refresh();
      toast("Added to today's journal.", "success", { action: { label: "Open", run: () => open(path) } });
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
  const [reading, dropReading] = useReading();
  // Asked once a visit: the core offers it once, and it stays until it is answered or Home is left.
  const [ask, setAsk] = useState<Entry | null>(null);
  const asked = useRef(false);
  const undo = useUndoRequests(() => void useStore.getState().refresh());
  const again = () => setAttempt((n) => n + 1);
  const today = new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });

  // A request that finishes while Home is open shows up without leaving the screen.
  useEffect(() => {
    const reload = () => setAttempt((n) => n + 1);
    const stops = [subscribe(events.requestsChanged(reload)), subscribe(events.historyChanged(reload))];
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
        if (!found.ask || asked.current) return;
        asked.current = true;
        setAsk(found.ask);
        void api.stepAsked(found.ask, false).catch(() => {});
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
        <UndoButton
          className={i === 0 ? "ghost" : "ghost reveal"}
          disabled={undo.busy}
          aria-label={`Undo ${entry.source?.name ?? entry.title}`}
          onClick={() => void undo.undo([entry.request])}
        />
      </RevealGroup>
    </li>
  );

  // The first section that has something is the one that carries weight.
  const focal =
    home &&
    (
      [
        ["waiting", home.waiting.length],
        ["trying", home.trying.length + (ask ? 1 : 0)],
        ["reading", reading.length],
        ["revisit", home.revisit.length],
        ["learned", home.learned.length],
        ["questions", home.open_questions.length],
      ] as const
    ).find(([, held]) => held > 0)?.[0];

  return (
    <div className="main single">
      <section className="panel card flush home" aria-label="Home">
        <div className="home-column">
          <header>
            <p className="secondary">{today}</p>
            <h2 className="home-title">Home</h2>
          </header>
          {error ? (
            <ErrorState
              title="Home could not be loaded."
              reason={error}
              actions={[{ label: "Try again", onClick: again }]}
            />
          ) : !home ? (
            <LoadingRows />
          ) : (
            <>
              {home.waiting.length > 0 && (
                <HomeSection title="Waiting for you" first>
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
                </HomeSection>
              )}
              <DecisionsDue />
              <Trying
                steps={home.trying}
                ask={ask}
                first={focal === "trying"}
                onAnswered={() => {
                  setAsk(null);
                  again();
                }}
              />
              {reading.length > 0 && (
                <ContinueReading reading={reading} onDrop={dropReading} first={focal === "reading"} />
              )}
              <RememberCard />
              {home.revisit.length > 0 && (
                <WorthRevisiting ideas={home.revisit} onChanged={again} first={focal === "revisit"} />
              )}
              {home.learned.length > 0 && (
                <HomeSection title="Learned lately" first={focal === "learned"} keep={KEEP}>
                  {home.learned.map(learnedRow)}
                </HomeSection>
              )}
              {home.open_questions.length > 0 && (
                <HomeSection title="Open questions" first={focal === "questions"} keep={KEEP}>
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
                </HomeSection>
              )}
              {focal === undefined && (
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
