// What the owner is trying: at most three planned steps, and for one of them, now and then, what
// came of it. The answer is kept under the idea as the owner's own experience.
import { useState } from "react";
import { api, type Entry } from "../../core/api";
import { useStore } from "../../core/store";
import { changeStep } from "../actions/EntryRows";
import { StepText } from "../actions/PlanForm";
import { HomeSection } from "./HomeSection";
import { toast } from "../../theme-kit/ui/toast";
import { undoWith } from "../history/undo";

const SHOWN = 3;

const same = (a: Entry, b: Entry) => a.path === b.path && a.text === b.text;
const open = (path: string) => void useStore.getState().open(path);

function Outcome(props: { step: Entry; onAnswered: () => void }) {
  const { step, onAnswered } = props;
  const [said, setSaid] = useState("");
  const [busy, setBusy] = useState(false);
  const answer = async (work: () => Promise<boolean>) => {
    setBusy(true);
    try {
      if (await work()) onAnswered();
    } catch (e) {
      useStore.getState().fail(e);
    } finally {
      setBusy(false);
    }
  };
  const keep = (worked: boolean) =>
    answer(async () => {
      const { flushAll } = useStore.getState();
      await flushAll();
      await api.stepOutcome(step, worked, said);
      toast("Kept under the idea as your experience.", "success", {
        action: { label: "Open", run: () => open(step.path) },
      });
      return true;
    });
  const notYet = () => answer(() => api.stepAsked(step, true).then(() => true));
  const drop = () =>
    answer(async () => {
      const now = await changeStep(step, { state: "dropped" });
      if (!now) return false;
      toast("Step dropped", "success", {
        undo: undoWith(() => changeStep(now, { state: "planned" })),
      });
      return true;
    });
  return (
    <div className="home-ask" role="group" aria-label={`Did it work? ${step.text}`}>
      <span>Did it work?</span>
      <input
        className="input grow"
        aria-label="What happened"
        placeholder="What happened, if you like"
        value={said}
        onChange={(e) => setSaid(e.target.value)}
      />
      <span className="home-answers">
        <button type="button" className="btn small" disabled={busy} onClick={() => void keep(true)}>
          Worked
        </button>
        <button type="button" className="btn small" disabled={busy} onClick={() => void keep(false)}>
          Didn't
        </button>
        <button type="button" className="btn ghost small" disabled={busy} onClick={() => void notYet()}>
          Not yet
        </button>
        {step.state === "planned" && (
          <button type="button" className="btn ghost small" disabled={busy} onClick={() => void drop()}>
            Drop
          </button>
        )}
      </span>
    </div>
  );
}

export function Trying(props: {
  steps: Entry[];
  /** The step whose outcome is asked during this visit. */
  ask: Entry | null;
  onAnswered: () => void;
  first?: boolean;
}) {
  const { steps, ask, onAnswered, first } = props;
  // The list is newer than the step held for the visit: its line may have moved.
  const asked = ask && (steps.find((s) => same(s, ask)) ?? ask);
  const shown = (asked ? [asked, ...steps.filter((s) => !same(s, asked))] : steps).slice(0, SHOWN);
  if (shown.length === 0) return null;

  const done = async (step: Entry) => {
    const now = await changeStep(step, { state: "done" });
    if (!now) return;
    if (asked && same(asked, step)) onAnswered();
    toast("Marked done", "success", {
      undo: undoWith(() => changeStep(now, { state: "planned" })),
    });
  };

  return (
    <HomeSection title="What you are trying" first={first}>
      {shown.map((step) => (
        <li key={`${step.path}:${step.text}`}>
          <div className="home-row">
            <button type="button" className="home-main home-title-link" onClick={() => open(step.path)}>
              <span>
                <StepText text={step.text} />
              </span>
              <span className="secondary truncate">{step.idea.name}</span>
            </button>
            {step.state === "planned" && (
              <button
                type="button"
                className="btn small"
                aria-label={`Done: ${step.text}`}
                onClick={() => void done(step)}
              >
                Done
              </button>
            )}
          </div>
          {asked && same(asked, step) && <Outcome step={step} onAnswered={onAnswered} />}
        </li>
      ))}
    </HomeSection>
  );
}
