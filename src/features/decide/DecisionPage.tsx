// One decision, laid out from its note: what speaks for and against each option side by side, what
// is missing, and last the owner's choice. The note holds everything; this only shows and adds to it.
import { LoaderCircle } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, type Decision, type DecisionLine } from "../../core/api";
import { useStore } from "../../core/store";
import { Markdown } from "../../design/Markdown";
import { optionsOf } from "../../design/options";
import { ErrorState, LoadingRows } from "../../design/ui";
import { Select } from "../../theme-kit/ui/Combobox";
import { DateField } from "../../theme-kit/ui/DateField";
import { type ChoiceDraft, dayIn, dayName, type LookBack, lookAgain, useDeciding } from "./state";
import { TurnedOut } from "./TurnedOut";

const same = (a: string | null, b: string | null) => a?.toLowerCase() === b?.toLowerCase();

function Lines(props: { title?: string; lines: string[]; from: string }) {
  if (props.lines.length === 0) return null;
  return (
    <section>
      {props.title && <h3 className="section-label">{props.title}</h3>}
      <ul className="decide-lines">
        {props.lines.map((line, i) => (
          <li key={i}>
            <Markdown text={line} from={props.from} />
          </li>
        ))}
      </ul>
    </section>
  );
}

/** One option with both of its sides, also when one is empty. */
function Option(props: { name: string | null; decision: Decision }) {
  const { name, decision } = props;
  const of = (lines: DecisionLine[]) => lines.filter((l) => same(l.option, name)).map((l) => l.text);
  const side = (title: string, lines: string[]) => (
    <div>
      <h4 className="section-label">{title}</h4>
      {lines.length > 0 ? (
        <Lines lines={lines} from={decision.path} />
      ) : (
        <p className="faint">Nothing noted.</p>
      )}
    </div>
  );
  const missing = name === null ? [] : of(decision.missing);
  return (
    <section className="card inset" aria-label={name ?? "Points on all of them"}>
      {(name !== null || decision.options.length > 0) && <h3>{name ?? "On all of them"}</h3>}
      {side("For", of(decision.pros))}
      {side("Against", of(decision.cons))}
      {missing.length > 0 && side("Missing", missing)}
    </section>
  );
}

const WHEN: Record<LookBack, string> = {
  none: "Do not look back",
  month: "In a month",
  quarter: "In three months",
  date: "On a day",
};
const WHEN_OPTIONS = optionsOf(WHEN);

function Choice(props: { decision: Decision }) {
  const { decision } = props;
  const { path } = decision;
  const kept = useDeciding((s) => s.drafts[path]);
  const [busy, setBusy] = useState(false);
  const saved: ChoiceDraft = {
    choice: decision.choice,
    why: decision.why,
    when: decision.look_back ? "date" : "none",
    day: decision.look_back ?? "",
  };
  const draft = kept ?? saved;
  const keep = (draft: ChoiceDraft | null) =>
    useDeciding.setState((s) => {
      const drafts = { ...s.drafts };
      if (draft) drafts[path] = draft;
      else delete drafts[path];
      return { drafts };
    });
  const change = (patch: Partial<ChoiceDraft>) => keep({ ...draft, ...patch });

  if (decision.made && !kept)
    return (
      <section>
        <h3 className="section-label">My choice</h3>
        <div className="decide-choice">
          <Markdown text={[decision.choice, decision.why].filter(Boolean).join("\n\n")} from={path} />
          {decision.look_back && !decision.due && (
            <p className="secondary">Look back on {dayName(decision.look_back)}</p>
          )}
          <div className="row">
            <button type="button" className="btn" onClick={() => keep(saved)}>
              Change
            </button>
          </div>
        </div>
      </section>
    );

  const days: Record<LookBack, () => string | null> = {
    none: () => null,
    month: () => dayIn(1),
    quarter: () => dayIn(3),
    date: () => draft.day || null,
  };
  const save = async () => {
    const { flushAll, refresh, fail } = useStore.getState();
    setBusy(true);
    try {
      await flushAll();
      await api.decisionChoose(path, draft.choice, draft.why, days[draft.when]());
      await refresh();
      keep(null);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };
  const ready = draft.choice.trim() !== "" && (draft.when !== "date" || draft.day !== "");
  return (
    <section>
      <h3 className="section-label">My choice</h3>
      <form
        className="decide-choice"
        onSubmit={(e) => {
          e.preventDefault();
          if (ready && !busy) void save();
        }}
      >
        <input
          className="input"
          aria-label="My choice"
          placeholder="What you choose, in a line"
          value={draft.choice}
          onChange={(e) => change({ choice: e.target.value })}
        />
        <textarea
          className="input"
          aria-label="Why"
          placeholder="Why"
          rows={3}
          value={draft.why}
          onChange={(e) => change({ why: e.target.value })}
        />
        <div className="row">
          <Select
            aria-label="Look back"
            value={draft.when}
            onChange={(when) => change({ when: when as LookBack })}
            options={WHEN_OPTIONS}
          />
          {draft.when === "date" && (
            <DateField label="Look back on" value={draft.day} onChange={(day) => change({ day })} />
          )}
        </div>
        <div className="row">
          <button type="submit" className="btn primary" disabled={busy || !ready}>
            Save my choice
          </button>
          {decision.made && (
            <button type="button" className="btn ghost" onClick={() => keep(null)}>
              Cancel
            </button>
          )}
        </div>
      </form>
    </section>
  );
}

export function DecisionPage(props: { path: string }) {
  const { path } = props;
  const revision = useStore((s) => s.revision);
  const looking = useDeciding((s) => s.again.includes(path));
  const [decision, setDecision] = useState<Decision | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const load = useCallback(async () => {
    try {
      setDecision(await api.decisionGet(path));
      setProblem(null);
    } catch (e) {
      setProblem(errorMessage(e));
    }
  }, [path]);
  useEffect(() => {
    void load();
  }, [load, revision]);

  const { go, open } = useStore.getState();
  const all = (
    <button type="button" className="btn ghost small" onClick={() => void go({ at: "decisions" })}>
      All decisions
    </button>
  );
  if (problem)
    return (
      <div className="page-inner decide">
        <div className="row">{all}</div>
        <ErrorState
          title="This decision cannot be shown."
          reason={problem}
          actions={[
            { label: "Try again", onClick: () => void load() },
            { label: "Open the note", onClick: () => void open(path) },
          ]}
        />
      </div>
    );
  if (!decision) return <LoadingRows shape="cards" />;

  const points = [...decision.pros, ...decision.cons];
  // An option named only in a line, after a rename by hand, still shows its points.
  const names = [...decision.options];
  for (const { option } of [...points, ...decision.missing])
    if (option && !names.some((n) => same(n, option))) names.push(option);
  const general = points.some((l) => l.option === null);
  // Ideas not sorted yet say it all; empty sides beside them would claim nothing was found.
  const sorted = points.length > 0 || decision.found.length === 0;

  return (
    <div className="page-inner decide">
      <div className="page-head">
        <div className="row">{all}</div>
        <h2>{decision.question}</h2>
      </div>
      <div className="row">
        <button type="button" className="btn" disabled={looking} onClick={() => void lookAgain(path)}>
          Look again
        </button>
        <button type="button" className="btn ghost" onClick={() => void open(path)}>
          Open the note
        </button>
        {looking && (
          <span className="secondary line" role="status">
            <LoaderCircle className="spin" aria-hidden />
            Looking for what is new
          </span>
        )}
      </div>
      {sorted ? (
        (names.length > 0 || general) && (
          <div className="decide-options">
            {names.map((name) => (
              <Option key={name} name={name} decision={decision} />
            ))}
            {general && <Option name={null} decision={decision} />}
          </div>
        )
      ) : (
        <Lines title="Options" lines={names} from={path} />
      )}
      <Lines title="Ideas on this" lines={decision.found} from={path} />
      <Lines title="Where your notes disagree" lines={decision.disagree} from={path} />
      <Lines
        title="Missing"
        lines={decision.missing.filter((l) => sorted === false || l.option === null).map((l) => l.text)}
        from={path}
      />
      <Lines title="Next steps to find out" lines={decision.steps} from={path} />
      <Choice decision={decision} />
      <Lines title="How it turned out" lines={decision.outcome} from={path} />
      {decision.due && (
        <section>
          <h3 className="section-label">How did it turn out?</h3>
          <TurnedOut path={path} />
        </section>
      )}
    </div>
  );
}
