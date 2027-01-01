// What a change to the selected items needs to know, asked in one small dialog each.
import { type ReactNode, useId, useMemo, useState } from "react";
import type { PropValue } from "../../../core/api";
import { errorMessage } from "../../../core/api/app";
import { isBoard, useStore } from "../../../core/store";
import { titleOf } from "../../../core/text";
import { optionsOf } from "../../../design/options";
import { SuggestInput } from "../../../design/SuggestInput";
import { Dialog } from "../../../design/ui";
import { Combobox, Select } from "../../../theme-kit/ui/Combobox";
import type { ValueType } from "../state";
import { valueFor } from "../state";
import type { Field } from "../Toolbar";
import { ValueField } from "../ValueField";
import { boardAction } from "./board";
import { countOf, type RunBulk } from "./useBulk";
import { toast } from "../../../theme-kit/ui/toast";

interface Props {
  paths: string[];
  run: RunBulk;
  onClose: () => void;
}

/** A dialog that carries out one thing, and stays with the reason when that did not work. */
function Ask(props: {
  title: string;
  action: string;
  ready: boolean;
  onSubmit: () => Promise<void>;
  onClose: () => void;
  children: ReactNode;
}) {
  const form = useId();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const submit = async () => {
    if (!props.ready || busy) return;
    setBusy(true);
    setError(null);
    try {
      await props.onSubmit();
      props.onClose();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={props.title}
      narrow
      onClose={props.onClose}
      foot={
        <>
          <button type="button" className="btn ghost" onClick={props.onClose}>
            Cancel
          </button>
          <button type="submit" form={form} className="btn primary" disabled={!props.ready || busy}>
            {props.action}
          </button>
        </>
      }
    >
      <form
        id={form}
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        {props.children}
        {error && (
          <p className="error-text" role="alert">
            {error}
          </p>
        )}
      </form>
    </Dialog>
  );
}

/** A topic as it is written: no `#`, words joined with hyphens. */
const topicText = (text: string) => text.trim().replace(/^#/, "").replace(/\s+/g, "-");

export type TopicTask = "add" | "move" | "remove";

export function TopicDialog(props: Props & { task: TopicTask; topic: string | null }) {
  const { task, paths, run } = props;
  const listing = useStore((s) => s.listing);
  // The topics the selected items carry, the most frequent first.
  const carried = useMemo(() => {
    const chosen = new Set(paths);
    const found = new Map<string, number>();
    for (const note of listing.notes)
      if (chosen.has(note.path)) for (const tag of note.tags) found.set(tag, (found.get(tag) ?? 0) + 1);
    return [...found].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  }, [listing, paths]);
  const here = props.topic?.toLowerCase();
  const [from, setFrom] = useState(carried.find(([tag]) => tag === here)?.[0] ?? carried[0]?.[0] ?? "");
  const [typed, setTyped] = useState("");
  const to = topicText(typed);
  const title = { add: "Add a topic", move: "Move to another topic", remove: "Remove a topic" }[task];
  const submit = () => {
    if (task === "add")
      return run(paths, { do: "add_topic", topic: to }, (items) => `Added #${to} to ${items}.`);
    if (task === "remove")
      return run(paths, { do: "remove_topic", topic: from }, (items) => `Removed #${from} from ${items}.`);
    return run(paths, { do: "move_topic", from, to }, (items) => `Moved ${items} from #${from} to #${to}.`);
  };
  return (
    <Ask
      title={title}
      action={{ add: "Add", move: "Move", remove: "Remove" }[task]}
      ready={(task === "remove" || to !== "") && (task === "add" || from !== "")}
      onSubmit={submit}
      onClose={props.onClose}
    >
      {task !== "add" && (
        <div className="field">
          <span>{task === "move" ? "From" : "Topic"}</span>
          <Combobox
            aria-label={task === "move" ? "From" : "Topic"}
            value={from}
            onChange={setFrom}
            options={carried.map(([tag, n]) => ({ value: tag, label: `#${tag} (${n})` }))}
          />
        </div>
      )}
      {task !== "remove" && (
        <label className="field">
          {task === "move" ? "To" : "Topic"}
          <SuggestInput
            aria-label={task === "move" ? "To" : "Topic"}
            value={typed}
            onChange={setTyped}
            suggestions={listing.tags.map((t) => t.tag)}
          />
        </label>
      )}
    </Ask>
  );
}

/** Text into a value of the property's type; the items of a list stand between commas. */
export function bulkValue(type: ValueType, text: string): PropValue {
  if (type !== "list") return valueFor(type, text);
  // A comma inside [[ ]] belongs to the link.
  const items = text.match(/(?:\[\[[^\]]*\]\]|[^,])+/g) ?? [];
  return { type, value: items.map((item) => item.trim()).filter(Boolean) };
}

const TASKS = optionsOf({ set: "Set to", remove: "Remove it" });

export function PropertyDialog(props: Props & { fields: Field[] }) {
  const { fields, paths, run } = props;
  const [id, setId] = useState(fields[0]?.id ?? "");
  const [task, setTask] = useState("set");
  const [typed, setTyped] = useState("");
  const field = fields.find((f) => f.id === id) ?? fields[0];
  const text = field?.type === "checkbox" ? typed || "true" : typed;
  const submit = () => {
    const value = task === "set" ? bulkValue(field.type, text.trim()) : null;
    return run(paths, { do: "property", key: field.id, value }, (items) =>
      value ? `Changed ${field.label} in ${items}.` : `Removed ${field.label} from ${items}.`,
    );
  };
  return (
    <Ask
      title={`Change a property of ${countOf(paths.length)}`}
      action={task === "set" ? "Change" : "Remove"}
      ready={!!field && (task === "remove" || text.trim() !== "")}
      onSubmit={submit}
      onClose={props.onClose}
    >
      <div className="field">
        <span>Property</span>
        <Combobox
          aria-label="Property"
          value={id}
          onChange={(next) => {
            setId(next);
            setTyped("");
          }}
          options={fields.map((f) => ({ value: f.id, label: f.label }))}
        />
      </div>
      <div className="field">
        <span>Change</span>
        <Select aria-label="Change" value={task} onChange={setTask} options={TASKS} />
      </div>
      {task === "set" && field && (
        <div className="field">
          <span>Value</span>
          <ValueField type={field.type} text={text} onChange={setTyped} />
          {field.type === "list" && <span className="hint">Separate several with commas.</span>}
        </div>
      )}
    </Ask>
  );
}

const RELATIONS = optionsOf({
  supports: "Supports",
  contradicts: "Contradicts",
  example_of: "Example of",
  applies_to: "Applies to",
});
const STRENGTHS = optionsOf({ strong: "Strong", medium: "Medium", weak: "Weak" });
type Connect = Extract<Parameters<RunBulk>[1], { do: "connect" }>;

export function ConnectDialog(props: Props) {
  const { paths, run } = props;
  const listing = useStore((s) => s.listing);
  // Items by the name shown; two of one name by their place.
  const byName = useMemo(() => {
    const found = new Map<string, string>();
    for (const note of listing.notes) {
      if (!note.item || (paths.length === 1 && note.path === paths[0])) continue;
      const title = titleOf(note.name, note.kind);
      found.set(found.has(title) ? note.path : title, note.path);
    }
    return found;
  }, [listing, paths]);
  const names = useMemo(() => [...byName.keys()], [byName]);
  const [name, setName] = useState("");
  const [relation, setRelation] = useState<Connect["relation"]>("supports");
  const [strength, setStrength] = useState<Connect["strength"]>("medium");
  const wanted = name.trim().toLowerCase();
  const title = byName.has(name.trim()) ? name.trim() : names.find((n) => n.toLowerCase() === wanted);
  const to = title === undefined ? undefined : byName.get(title);
  return (
    <Ask
      title={`Connect ${countOf(paths.length)}`}
      action="Connect"
      ready={to !== undefined}
      onSubmit={() =>
        run(
          paths,
          { do: "connect", to: to!, relation, strength },
          (items) => `Connected ${items} to "${title}".`,
        )
      }
      onClose={props.onClose}
    >
      <div className="field">
        <span>Each selected item</span>
        <Select
          aria-label="Relation"
          value={relation}
          onChange={(next) => setRelation(next as Connect["relation"])}
          options={RELATIONS}
        />
      </div>
      <label className="field">
        Item
        <SuggestInput
          aria-label="Item"
          placeholder="Find an item by name"
          value={name}
          onChange={setName}
          suggestions={names}
        />
      </label>
      <div className="field">
        <span>Strength</span>
        <Select
          aria-label="Strength"
          value={strength}
          onChange={(next) => setStrength(next as Connect["strength"])}
          options={STRENGTHS}
        />
      </div>
    </Ask>
  );
}

export function BoardDialog(props: Props) {
  const { paths, run } = props;
  const files = useStore((s) => s.listing.files);
  const boards = files.filter((f) => isBoard(f.path));
  const [typed, setTyped] = useState("");
  const name = typed.trim();
  const board = boards.find((b) => b.name.toLowerCase() === name.toLowerCase());
  const submit = async () => {
    await useStore.getState().flushAll();
    const { action, added } = await boardAction(board?.path ?? null, board?.name ?? name, paths);
    const shown = board?.name ?? name;
    if (added.length === 0) return void toast(`"${shown}" shows the selected items already.`, "info");
    await run(added, action, (items) => `Put ${items} on "${shown}".`);
  };
  return (
    <Ask
      title={`Put ${countOf(paths.length)} on a board`}
      action={name && !board ? "Create board" : "Put on board"}
      ready={name !== ""}
      onSubmit={submit}
      onClose={props.onClose}
    >
      <label className="field">
        Board
        <SuggestInput
          aria-label="Board"
          value={typed}
          onChange={setTyped}
          suggestions={boards.map((b) => b.name)}
        />
        <span className="hint">A new board is made when none has this name.</span>
      </label>
    </Ask>
  );
}
