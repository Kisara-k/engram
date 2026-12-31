// Decisions being made and made: the ideas for and against, what is missing, and the choice.
import { LoaderCircle } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, type DecisionRow } from "../../core/api";
import { useStore } from "../../core/store";
import { ErrorState, LoadingRows } from "../../design/ui";
import { MarkdownInput } from "../notes/editor";
import { DecisionPage } from "./DecisionPage";
import { dayName, start, useDeciding } from "./state";
import "./decide.css";

function Rows(props: { title: string; rows: DecisionRow[] }) {
  if (props.rows.length === 0) return null;
  return (
    <section>
      <h3 className="section-label">{props.title}</h3>
      <ul className="decide-list">
        {props.rows.map((row) => (
          <li key={row.path} className="list-row">
            <button
              type="button"
              className="link"
              onClick={() => void useStore.getState().go({ at: "decisions", path: row.path })}
            >
              {row.question}
            </button>
            {row.made && row.choice && <span className="secondary truncate grow">{row.choice}</span>}
            {row.made && row.look_back && !row.due && (
              <span className="faint">Look back {dayName(row.look_back)}</span>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

function Overview(props: { question?: string }) {
  const revision = useStore((s) => s.revision);
  const { question, starting } = useDeciding();
  const [rows, setRows] = useState<DecisionRow[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    if (props.question) useDeciding.setState({ question: props.question });
  }, [props.question]);

  const load = useCallback(async () => {
    try {
      setRows(await api.decisionsList());
      setProblem(null);
    } catch (e) {
      setProblem(errorMessage(e));
    }
  }, []);
  useEffect(() => {
    void load();
  }, [load, revision]);

  const ask = (text: string) => {
    if (text.trim() && !starting) void start(text);
  };
  return (
    <div className="page-inner decide">
      <div className="page-head">
        <h2>Decisions</h2>
      </div>
      <div className="decide-ask">
        <MarkdownInput
          className="input-box"
          label="What are you deciding?"
          placeholder="What are you deciding?"
          value={question}
          onChange={(text) => useDeciding.setState({ question: text })}
          onSubmit={ask}
          disabled={starting}
        />
        <p className="hint">
          If you know your options, put each on a line of its own below the question (Shift+Enter).
        </p>
        <div className="row">
          <button
            type="button"
            className="btn primary"
            disabled={starting || !question.trim()}
            onClick={() => ask(question)}
          >
            Gather what I know
          </button>
          {starting && (
            <span className="secondary line" role="status">
              <LoaderCircle className="spin" aria-hidden />
              Looking through your ideas
            </span>
          )}
        </div>
      </div>
      {problem ? (
        <ErrorState
          title="Your decisions cannot be shown."
          reason={problem}
          actions={[{ label: "Try again", onClick: () => void load() }]}
        />
      ) : !rows ? (
        <LoadingRows />
      ) : (
        <>
          <Rows title="Open" rows={rows.filter((r) => !r.made)} />
          <Rows title="Made" rows={rows.filter((r) => r.made)} />
        </>
      )}
    </div>
  );
}

export function DecisionsView(props: { path?: string; question?: string }) {
  return (
    <div className="main single">
      <section className="panel card flush" aria-label="Decisions">
        <div className="page">
          {props.path ? <DecisionPage path={props.path} /> : <Overview question={props.question} />}
        </div>
      </section>
    </div>
  );
}
