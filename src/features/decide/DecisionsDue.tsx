// One decision whose look-back day has come, on Home. Left alone on a few days, it is not brought up
// again; it stays in Decisions.
import { useEffect, useState } from "react";
import { api, type DecisionRow } from "../../core/api";
import { useStore } from "../../core/store";
import { toAsk } from "./state";
import { TurnedOut } from "./TurnedOut";
import "./decide.css";

export function DecisionsDue() {
  const revision = useStore((s) => s.revision);
  const [due, setDue] = useState<DecisionRow | null>(null);
  useEffect(() => {
    let live = true;
    api.decisionsList().then(
      (all) => live && setDue(toAsk(all.filter((d) => d.due))),
      // Home stands without it; Decisions says what is wrong.
      () => live && setDue(null),
    );
    return () => {
      live = false;
    };
  }, [revision]);
  if (!due) return null;
  return (
    <section className="home-section decide-due" aria-label="How did it turn out?">
      <h3 className="section-label">How did it turn out?</h3>
      <div className="home-main">
        <button
          type="button"
          className="home-title-link"
          onClick={() => void useStore.getState().go({ at: "decisions", path: due.path })}
        >
          {due.question}
        </button>
        {due.choice && <span className="secondary">You chose: {due.choice}</span>}
      </div>
      <TurnedOut key={due.path} path={due.path} />
    </section>
  );
}
