// The form that words a step as a plan, and how such a step reads.
import { useEffect, useId, useRef, useState } from "react";
import type { Entry, StepDraft } from "../../core/api";
import { asAction, readPlan, writePlan } from "./plan";

export function StepText(props: { text: string }) {
  const plan = readPlan(props.text);
  if (!plan) return props.text;
  return (
    <>
      <span className="plan-word">When</span> {plan.when}
      <span className="plan-word">, I will</span> {plan.then}
    </>
  );
}

/** Never waits for the draft: it fills only what the owner has not touched. */
export function PlanForm(props: {
  entry: Entry;
  /** The plan the step already is. */
  plan?: StepDraft;
  draft?: Promise<StepDraft | null>;
  onSave: (entry: Entry, to: { text: string }) => Promise<Entry | null>;
  onDone: () => void;
}) {
  const { entry, plan, draft, onSave, onDone } = props;
  const [when, setWhen] = useState(plan?.when ?? "");
  const [then, setThen] = useState(plan?.then ?? asAction(entry.text));
  const [drafting, setDrafting] = useState(draft !== undefined);
  const [busy, setBusy] = useState(false);
  const touched = useRef({ when: false, then: false });
  const hint = useId();

  useEffect(() => {
    if (!draft) return;
    let alive = true;
    void draft.then((found) => {
      if (!alive) return;
      setDrafting(false);
      if (found && !touched.current.when) setWhen(found.when);
      if (found && !touched.current.then) setThen(found.then);
    });
    return () => {
      alive = false;
    };
  }, [draft]);

  const text = writePlan({ when, then });
  const save = async () => {
    if (!text || busy) return;
    setBusy(true);
    const saved = text === entry.text || (await onSave(entry, { text }));
    setBusy(false);
    if (saved) onDone();
  };

  return (
    <form
      className="plan-form"
      aria-label="When will you do it?"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.stopPropagation();
        onDone();
      }}
    >
      <label>
        When
        <input
          className="input"
          autoFocus
          value={when}
          placeholder={drafting ? "Thinking of a moment" : "I sit down at my desk"}
          aria-describedby={drafting ? hint : undefined}
          onChange={(e) => {
            touched.current.when = true;
            setWhen(e.target.value);
          }}
        />
      </label>
      <label>
        I will
        <input
          className="input"
          value={then}
          onChange={(e) => {
            touched.current.then = true;
            setThen(e.target.value);
          }}
        />
      </label>
      <div className="plan-actions">
        <button type="submit" className="btn small" disabled={!text || busy}>
          Save
        </button>
        <button type="button" className="btn ghost small" onClick={onDone}>
          {plan ? "Cancel" : "Skip"}
        </button>
        <span id={hint} className="sr-only" role="status">
          {drafting ? "A suggestion is being written." : ""}
        </span>
      </div>
    </form>
  );
}
