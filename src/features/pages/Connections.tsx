// What an item is connected with and why, and finding more: candidates by shared words, judged by
// the model where there is one.
import { Sparkles, X } from "lucide-react";
import { useState } from "react";
import {
  api,
  type ItemRef,
  type Relation,
  type Tie,
  type TieRelation,
  type TieSuggestion,
  type TieSuggestions,
} from "../../core/api";
import { useStore } from "../../core/store";
import { contextText } from "../../core/text";
import { optionsOf } from "../../design/options";
import { IconButton, StrengthBars } from "../../design/ui";
import { Select } from "../../theme-kit/ui/Combobox";
import { connect, RELATION_WORDS, written } from "./connect";
import { ItemRow } from "./sections";
import { toast } from "../../theme-kit/ui/toast";
import { undoWith } from "../history/undo";

const GROUPS: [TieRelation, string][] = [
  ["supports", "Supports"],
  ["contradicts", "Contradicts"],
  ["example_of", "Example of"],
  ["applies_to", "Applies to"],
  ["concept", "Concepts"],
];

function TieRow(props: { tie: Tie; page: ItemRef }) {
  const { tie, page } = props;
  const [editing, setEditing] = useState(false);
  const incoming = tie.direction === "in";
  const around = incoming ? contextText(tie.context, page.name) : "";
  const save = (text: string) => {
    const reason = text.trim();
    if (reason === (tie.reason ?? "")) return;
    const [from, to] = incoming ? [tie.item.path, page.path] : [page.path, tie.item.path];
    void written(() => api.tieReason(from, to, tie.relation as Relation, reason));
  };
  // Only a line with a strength takes a reason: a concept or a source is named without one.
  const editable = tie.strength !== null;
  return (
    <div className="tie">
      <ItemRow
        item={tie.item}
        controls={
          editable && !tie.reason && !editing ? (
            <button
              type="button"
              className="btn ghost small"
              aria-label={`Say why this is connected with ${tie.item.name}`}
              onClick={() => setEditing(true)}
            >
              Say why
            </button>
          ) : undefined
        }
      >
        <span className="page-row-facts">
          {tie.strength && <StrengthBars strength={tie.strength} />}
          {incoming && <span className="page-faint">points here</span>}
        </span>
      </ItemRow>
      {editing ? (
        <input
          className="input tie-why-input"
          aria-label={`Why this is connected with ${tie.item.name}`}
          placeholder="Why are they connected?"
          autoFocus
          defaultValue={tie.reason ?? ""}
          onBlur={(e) => {
            setEditing(false);
            save(e.target.value);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") e.currentTarget.blur();
            if (e.key === "Escape") {
              e.currentTarget.value = tie.reason ?? "";
              setEditing(false);
            }
          }}
        />
      ) : tie.reason && editable ? (
        <button type="button" className="tie-why" title="Change why" onClick={() => setEditing(true)}>
          {contextText(tie.reason)}
        </button>
      ) : (
        (tie.reason || around) && <p className="tie-context">{tie.reason ?? around}</p>
      )}
      {tie.both_hold && <p className="tie-context">Both hold: {contextText(tie.both_hold)}</p>}
    </div>
  );
}

export function Connections(props: { ties: Tie[]; page: ItemRef }) {
  return (
    <>
      {GROUPS.map(([relation, label]) => {
        const found = props.ties.filter((t) => t.relation === relation);
        if (found.length === 0) return null;
        return (
          <div key={relation} className="tie-group">
            <h3 className="tie-group-title">{label}</h3>
            {found.map((t) => (
              <TieRow key={`${t.direction}:${t.item.path}`} tie={t} page={props.page} />
            ))}
            {relation === "contradicts" && (
              <button
                type="button"
                className="btn ghost small page-action"
                onClick={() => void useStore.getState().go({ at: "disagreements", path: props.page.path })}
              >
                Compare side by side
              </button>
            )}
          </div>
        );
      })}
    </>
  );
}

const CHOICES = optionsOf(RELATION_WORDS);

function Suggested(props: { path: string; suggestion: TieSuggestion; onGone: () => void }) {
  const { path, suggestion: s, onGone } = props;
  const [relation, setRelation] = useState<Relation>(s.relation);
  const [busy, setBusy] = useState(false);
  const { item } = s;

  const accept = async () => {
    setBusy(true);
    const [from, to] = s.incoming ? [item.path, path] : [path, item.path];
    if (await connect(from, to, relation, s.strength, s.reason)) onGone();
    else setBusy(false);
  };
  const decline = async () => {
    const { fail } = useStore.getState();
    try {
      await api.suggestionDecline(path, item.path, true);
      onGone();
      toast(`"${item.name}" will not be suggested here again.`, "info", {
        undo: undoWith(() => api.suggestionDecline(path, item.path, false)),
      });
    } catch (e) {
      fail(e);
    }
  };

  return (
    <li className="tie">
      <ItemRow item={item}>
        <span className="page-row-facts">
          <Select
            className="quiet suggestion-relation"
            aria-label={`How it is connected with ${item.name}`}
            value={relation}
            onChange={(chosen) => setRelation(chosen as Relation)}
            options={CHOICES}
          />
          {s.incoming && <span className="page-faint">points here</span>}
          <button type="button" className="btn small" disabled={busy} onClick={() => void accept()}>
            Connect
          </button>
          <IconButton
            tiny
            label={`Do not suggest ${item.name} here again`}
            icon={<X aria-hidden />}
            disabled={busy}
            onClick={() => void decline()}
          />
        </span>
      </ItemRow>
      <p className="tie-context">{s.reason}</p>
    </li>
  );
}

export function Suggest(props: { path: string; ties: Tie[]; quiet?: boolean }) {
  const { path, ties, quiet } = props;
  const [answer, setAnswer] = useState<TieSuggestions | null>(null);
  const [gone, setGone] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const run = async () => {
    setBusy(true);
    const found = await written(() => api.suggestConnections(path));
    if (found) {
      setAnswer(found);
      setGone([]);
    }
    setBusy(false);
  };
  // What was connected meanwhile, here or elsewhere, is no suggestion any more.
  const left = (answer?.found ?? []).filter(
    (s) => !gone.includes(s.item.path) && !ties.some((t) => t.item.path === s.item.path),
  );
  return (
    <div className="suggestions">
      {answer?.said && left.length > 0 && <p className="page-secondary">{answer.said}</p>}
      {left.length > 0 && (
        <ul aria-label="Suggested connections">
          {left.map((s) => (
            <Suggested
              key={s.item.path}
              path={path}
              suggestion={s}
              onGone={() => setGone((all) => [...all, s.item.path])}
            />
          ))}
        </ul>
      )}
      {answer?.found.length === 0 && (
        <p className="page-secondary" role="status">
          No convincing connection was found.
        </p>
      )}
      <button
        type="button"
        className={quiet ? "btn ghost small page-action" : "btn small page-action"}
        disabled={busy}
        onClick={() => void run()}
      >
        <Sparkles aria-hidden /> {busy ? "Thinking" : "Suggest connections"}
      </button>
    </div>
  );
}
