// Pairs that contradict each other, side by side with what each rests on, and how they stand.
import { useCallback, useEffect, useId, useState } from "react";
import { api, type Claim, type Disagreement, type DisagreementOutcome, errorMessage } from "../../core/api";
import { useStore } from "../../core/store";
import { contextText } from "../../core/text";
import { Markdown } from "../../design/Markdown";
import { Chip, EmptyState, ErrorState, LoadingRows } from "../../design/ui";
import { undoing } from "../history/undo";
import { written } from "./connect";
import "./pages.css";
import { toast } from "../../theme-kit/ui/toast";

const open = (path: string, anchor?: string) => void useStore.getState().open(path, { anchor });

const isSettled = (d: Disagreement) => !!(d.both_hold || d.one.superseded || d.other.superseded);

function Side(props: { claim: Claim; onReplaces?: () => void; busy: boolean }) {
  const { claim, onReplaces, busy } = props;
  return (
    <article className="claim" aria-label={claim.item.name}>
      <h4>
        <button type="button" className="claim-name" onClick={() => open(claim.item.path)}>
          {claim.item.name}
        </button>
      </h4>
      {claim.superseded && <p className="secondary">Replaced by {claim.superseded.name}.</p>}
      <Markdown text={claim.text} from={claim.item.path} />
      {claim.sources.map((source) => (
        <div key={source.path} className="claim-source">
          <Chip kind="source" onClick={() => open(source.path)}>
            {source.name}
          </Chip>
          {source.passages.map(
            (p) =>
              p.path && (
                <blockquote key={`${p.path}${p.anchor}`}>
                  {p.text}{" "}
                  <button
                    type="button"
                    className="btn ghost small passage"
                    title={`Read the passage in ${source.name}`}
                    onClick={() => open(p.path!, p.anchor)}
                  >
                    {p.label || "passage"}
                  </button>
                </blockquote>
              ),
          )}
        </div>
      ))}
      {onReplaces && (
        <button type="button" className="btn small claim-replaces" disabled={busy} onClick={onReplaces}>
          This one replaces the other
        </button>
      )}
    </article>
  );
}

function Pair(props: { pair: Disagreement; onSettled: () => void }) {
  const { pair } = props;
  const { one, other } = pair;
  const [when, setWhen] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const hint = useId();
  const settled = isSettled(pair);

  const settle = async (outcome: DisagreementOutcome, said: string) => {
    setBusy(true);
    const id = await written(() => api.disagreementSettle(one.item.path, other.item.path, outcome));
    setBusy(false);
    if (id === null) return;
    setWhen(null);
    toast(said, "success", { undo: undoing(id) });
    props.onSettled();
  };
  const replaces = (newer: Claim, older: Claim) =>
    settled || !newer.replaceable || !older.replaceable
      ? undefined
      : () =>
          void settle(
            { outcome: "replaced", newer: newer.item.path },
            `"${newer.item.name}" replaces "${older.item.name}".`,
          );
  // Replaced by a third idea, the pair is not what was settled: that is taken back on its own page.
  const reopens =
    !!pair.both_hold || one.superseded?.path === other.item.path || other.superseded?.path === one.item.path;

  return (
    <section className="disagreement" aria-label={`${one.item.name} and ${other.item.name}`}>
      {pair.reason && <p className="secondary">{contextText(pair.reason)}</p>}
      <div className="claims">
        <Side claim={one} busy={busy} onReplaces={replaces(one, other)} />
        <Side claim={other} busy={busy} onReplaces={replaces(other, one)} />
      </div>
      {pair.both_hold && <p>Both hold: {contextText(pair.both_hold)}</p>}
      {settled ? (
        reopens && (
          <button
            type="button"
            className="btn ghost small page-action"
            disabled={busy}
            onClick={() => void settle({ outcome: "open" }, "Open again.")}
          >
            Open it again
          </button>
        )
      ) : when === null ? (
        <button type="button" className="btn small page-action" disabled={busy} onClick={() => setWhen("")}>
          Both hold, in different cases
        </button>
      ) : (
        <form
          className="both-hold"
          onSubmit={(e) => {
            e.preventDefault();
            if (when.trim())
              void settle({ outcome: "both_hold", when: when.trim() }, "Noted when each of them holds.");
          }}
        >
          <label className="field" htmlFor={hint}>
            When does each of them hold?
            <input
              id={hint}
              className="input"
              autoFocus
              value={when}
              onChange={(e) => setWhen(e.target.value)}
              onKeyDown={(e) => e.key === "Escape" && setWhen(null)}
            />
          </label>
          <button type="submit" className="btn small" disabled={busy || !when.trim()}>
            Save
          </button>
          <button type="button" className="btn ghost small" onClick={() => setWhen(null)}>
            Cancel
          </button>
        </form>
      )}
    </section>
  );
}

export function DisagreementsView(props: { path?: string }) {
  const { path } = props;
  const revision = useStore((s) => s.revision);
  const [pairs, setPairs] = useState<Disagreement[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const load = useCallback(
    () =>
      api.disagreements().then(
        (found) => {
          setPairs(found);
          setProblem(null);
        },
        (e) => setProblem(errorMessage(e)),
      ),
    [],
  );
  useEffect(() => {
    void load();
  }, [load, revision]);

  const about = (d: Disagreement) => d.one.item.path === path || d.other.item.path === path;
  const ordered = [...(pairs ?? [])].sort((a, b) => Number(about(b)) - Number(about(a)));
  const unsettled = ordered.filter((d) => !isSettled(d));
  const settled = ordered.filter(isSettled);
  const list = (found: Disagreement[]) =>
    found.map((d) => (
      <Pair key={`${d.one.item.path}|${d.other.item.path}`} pair={d} onSettled={() => void load()} />
    ));

  return (
    <div className="main single">
      <section className="panel card flush" aria-label="Disagreements">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>Disagreements</h2>
              {pairs && pairs.length > 0 && (
                <p>What contradicts each other. Settle a pair when you know, or leave it open.</p>
              )}
            </div>
            {problem ? (
              <ErrorState
                title="The disagreements cannot be shown."
                reason={problem}
                actions={[{ label: "Try again", onClick: () => void load() }]}
              />
            ) : !pairs ? (
              <LoadingRows shape="cards" />
            ) : pairs.length === 0 ? (
              <EmptyState
                action={{
                  label: "Back to Ideas",
                  onClick: () => void useStore.getState().go({ at: "collection", kind: "idea" }),
                }}
              >
                Ideas that contradict each other stand here side by side. There are none.
              </EmptyState>
            ) : (
              <>
                {list(unsettled)}
                {settled.length > 0 && (
                  <>
                    <h3 className="section-label">Settled</h3>
                    {list(settled)}
                  </>
                )}
              </>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
