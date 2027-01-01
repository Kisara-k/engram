// Upkeep on request: ideas that say the same, topics that mean the same and steps long untouched.
// Nothing changes until one is accepted, and each acceptance can be undone.
import { LoaderCircle, Sparkles } from "lucide-react";
import { type ReactNode, useState } from "react";
import { api, type Upkeep, type UpkeepAction } from "../../core/api";
import { useStore } from "../../core/store";
import { Chip } from "../../design/ui";
import { ConflictDialog } from "../history/ConflictDialog";
import { useUndoRequests } from "../history/useUndoRequests";
import { UndoButton } from "../../theme-kit/ui/UndoButton";

function Proposal(props: { children: ReactNode; action: string; apply: UpkeepAction }) {
  const [done, setDone] = useState<number | "left" | null>(null);
  const [busy, setBusy] = useState(false);
  const undo = useUndoRequests((ok) => ok && setDone(null));
  const { fail, showChanges, flushAll, refresh } = useStore.getState();

  const accept = async () => {
    setBusy(true);
    try {
      await flushAll();
      setDone(await api.upkeepApply(props.apply));
      await refresh();
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  if (done === "left") return null;
  return (
    <div className="tidy-row">
      <div className="tidy-what">{props.children}</div>
      {done === null ? (
        <div className="line">
          <button type="button" className="btn small" disabled={busy} onClick={() => void accept()}>
            {props.action}
          </button>
          <button type="button" className="btn ghost small" onClick={() => setDone("left")}>
            Leave as it is
          </button>
        </div>
      ) : (
        <div className="line">
          <span className="secondary" role="status">
            Done
          </span>
          <button type="button" className="btn ghost small" onClick={() => void showChanges([done])}>
            Show
          </button>
          <UndoButton className="ghost" disabled={undo.busy} onClick={() => void undo.undo([done])} />
          {undo.conflict && (
            <ConflictDialog
              conflict={undo.conflict}
              onKeep={(choice) => void undo.keep(choice)}
              onClose={undo.close}
            />
          )}
        </div>
      )}
    </div>
  );
}

export function Tidy() {
  const [found, setFound] = useState<Upkeep | null>(null);
  const [busy, setBusy] = useState(false);
  const { open, fail } = useStore.getState();

  const look = async () => {
    setBusy(true);
    try {
      setFound(await api.upkeepPropose());
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  const idea = (item: { path: string; name: string }) => (
    <Chip kind="idea" onClick={() => void open(item.path)}>
      {item.name}
    </Chip>
  );
  const nothing = found && found.ideas.length + found.topics.length + found.steps.length === 0;

  return (
    <div className="card inset">
      <div className="card-head">
        <h3 className="grow">Tidy up</h3>
        <button type="button" className="btn small" disabled={busy} onClick={() => void look()}>
          {busy ? <LoaderCircle className="spin" aria-hidden /> : <Sparkles aria-hidden />}
          {found ? "Look again" : "Look for doubles"}
        </button>
      </div>
      <p className="hint">
        Finds ideas and topics that mean the same, and steps untouched for three months. Nothing changes until
        you accept it.
      </p>
      {found?.said && <p className="hint">{found.said}</p>}
      {nothing && <p className="secondary">Nothing to tidy.</p>}
      {found?.ideas.map((pair) => (
        <Proposal
          key={`${pair.keep.path}>${pair.other.path}`}
          action="Join"
          apply={{ do: "join_ideas", keep: pair.keep.path, other: pair.other.path }}
        >
          <div className="row">
            {idea(pair.other)} <span className="secondary">into</span> {idea(pair.keep)}
          </div>
          <p className="hint">{pair.reason}</p>
        </Proposal>
      ))}
      {found?.topics.map((pair) => (
        <Proposal
          key={`${pair.from}>${pair.to}`}
          action="Merge"
          apply={{ do: "merge_topics", from: pair.from, to: pair.to }}
        >
          <div>
            Topic {pair.from} <span className="secondary">into</span> {pair.to}
          </div>
          <p className="hint">{pair.reason}</p>
        </Proposal>
      ))}
      {found?.steps.map((step) => (
        <Proposal
          key={`${step.path}:${step.line}`}
          action="Drop step"
          apply={{ do: "drop_step", path: step.path, line: step.line, written: step.written }}
        >
          <div>{step.text}</div>
          <div className="row">{idea(step.idea)}</div>
        </Proposal>
      ))}
    </div>
  );
}
