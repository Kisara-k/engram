// One quiet toolbar: layout, sort, filter, group and columns, with the active conditions as chips.
import { ArrowUpDown, Columns3, LayoutGrid, ListFilter, Rows3, Table2 } from "lucide-react";
import { useId, useState } from "react";
import type { Column, Condition, PropertyInfo } from "../../core/api";
import { Chip, Dialog, Menu } from "../../design/ui";
import { formatDate } from "./cells/Value";
import {
  type Arrangement,
  needsValue,
  OP_LABEL,
  type Op,
  opsFor,
  typeOf,
  type ValueType,
  valueFor,
} from "./state";

export interface Field {
  id: string;
  label: string;
  type: ValueType;
}

const BUILT_IN: Record<string, [string, ValueType]> = {
  name: ["Name", "text"],
  changed: ["Changed", "datetime"],
  connections: ["Connections", "number"],
  ideas: ["Ideas", "number"],
};
const LABELS: Record<string, string> = { created: "Added", tags: "Topics" };
/** Kept by the app for itself, not something to show or filter by. */
const HIDDEN = new Set(["type", "aliases", "cssclasses"]);

/**
 * What can be shown, sorted, filtered and grouped by: the shown columns, the properties this kind
 * carries, then the built-ins and everything else.
 */
export function fieldsOf(columns: Column[], catalogue: PropertyInfo[], kind: string | null): Field[] {
  const out = new Map<string, Field>();
  for (const c of columns) out.set(c.id, { id: c.id, label: c.label, type: typeOf(c) });
  const add = (own: boolean) => {
    if (kind === "board") return;
    for (const p of catalogue) {
      if (out.has(p.key) || HIDDEN.has(p.key)) continue;
      if (own && !p.used_by?.includes(kind ?? "")) continue;
      const label = LABELS[p.key] ?? p.key.charAt(0).toUpperCase() + p.key.slice(1);
      out.set(p.key, { id: p.key, label, type: p.type });
    }
  };
  add(true);
  for (const [id, [label, type]] of Object.entries(BUILT_IN)) {
    if (id === "ideas" && kind !== "source") continue;
    if (!out.has(id)) out.set(id, { id, label, type });
  }
  add(false);
  return [...out.values()];
}

function conditionText(condition: Condition, fields: Field[]): string {
  const name = fields.find((f) => f.id === condition.property)?.label ?? condition.property;
  const value = condition.value;
  const shown = !value
    ? ""
    : value.type === "checkbox"
      ? value.value
        ? " yes"
        : " no"
      : ` ${value.type === "date" ? formatDate(value.value) : String(value.value)}`;
  return `${name} ${OP_LABEL[condition.op]}${shown}`;
}

export function Toolbar(props: {
  fields: Field[];
  shown: string[];
  arrangement: Arrangement;
  onArrange: (next: Partial<Arrangement>) => void;
}) {
  const { fields, shown, arrangement, onArrange } = props;
  const [filtering, setFiltering] = useState(false);
  const [sort] = arrangement.sort;
  const { group, where, layout } = arrangement;
  const labelOf = (id: string) => fields.find((f) => f.id === id)?.label ?? id;
  const way = (direction: string) => (direction === "ASC" ? "ascending" : "descending");
  return (
    <div className="collection-toolbar" role="toolbar" aria-label="Arrange">
      {where.map((condition, i) => (
        <Chip
          key={i}
          removeLabel={`Remove filter: ${conditionText(condition, fields)}`}
          onRemove={() => onArrange({ where: where.filter((_, j) => j !== i) })}
        >
          {conditionText(condition, fields)}
        </Chip>
      ))}
      <span className="grow" />
      <div className="segmented" role="group" aria-label="Layout">
        <button
          type="button"
          aria-pressed={layout === "table"}
          onClick={() => onArrange({ layout: "table" })}
        >
          <Table2 aria-hidden /> Table
        </button>
        <button
          type="button"
          aria-pressed={layout === "cards"}
          onClick={() => onArrange({ layout: "cards" })}
        >
          <LayoutGrid aria-hidden /> Cards
        </button>
      </div>
      <Menu
        label={sort ? `Sort: ${labelOf(sort.property)}, ${way(sort.direction)}` : "Sort"}
        icon={<ArrowUpDown aria-hidden />}
        items={fields.map((f) => ({
          label: f.label,
          checked: sort?.property === f.id,
          onSelect: () =>
            onArrange({
              sort: [
                {
                  property: f.id,
                  direction: sort?.property === f.id && sort.direction === "ASC" ? "DESC" : "ASC",
                },
              ],
            }),
        }))}
      />
      <button
        type="button"
        className="icon-button"
        aria-label="Add a filter"
        title="Add a filter"
        onClick={() => setFiltering(true)}
      >
        <ListFilter aria-hidden />
      </button>
      <Menu
        label={group ? `Grouped by ${labelOf(group.property)}` : "Group"}
        icon={<Rows3 aria-hidden />}
        items={[
          { label: "No grouping", checked: !group, onSelect: () => onArrange({ group: null }) },
          ...fields
            .filter((f) => f.id !== "name")
            .map((f) => ({
              label: f.label,
              checked: group?.property === f.id,
              onSelect: () => onArrange({ group: { property: f.id, direction: "ASC" as const } }),
            })),
        ]}
      />
      <Menu
        label="Columns"
        icon={<Columns3 aria-hidden />}
        items={fields
          .filter((f) => f.id !== "name")
          .map((f) => ({
            label: f.label,
            checked: shown.includes(f.id),
            onSelect: () =>
              onArrange({
                columns: shown.includes(f.id) ? shown.filter((id) => id !== f.id) : [...shown, f.id],
              }),
          }))}
      />
      {filtering && (
        <FilterDialog
          fields={fields}
          onAdd={(condition) => onArrange({ where: [...where, condition] })}
          onClose={() => setFiltering(false)}
        />
      )}
    </div>
  );
}

function FilterDialog(props: {
  fields: Field[];
  onAdd: (condition: Condition) => void;
  onClose: () => void;
}) {
  const form = useId();
  const [id, setId] = useState(props.fields[0]?.id ?? "name");
  const field = props.fields.find((f) => f.id === id) ?? props.fields[0];
  const type = field?.type ?? "text";
  const [chosen, setOp] = useState<Op | null>(null);
  const ops = opsFor(type);
  const op = chosen && ops.includes(chosen) ? chosen : ops[0];
  const [typed, setText] = useState("");
  const text = type === "checkbox" ? typed || "true" : typed;
  const ready = !needsValue(op) || text.trim() !== "";
  return (
    <Dialog
      title="Add a filter"
      narrow
      onClose={props.onClose}
      foot={
        <>
          <button type="button" className="quiet-button" onClick={props.onClose}>
            Cancel
          </button>
          <button type="submit" form={form} className="primary-button" disabled={!ready}>
            Add filter
          </button>
        </>
      }
    >
      <form
        id={form}
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          if (!ready) return;
          props.onAdd({ property: id, op, value: needsValue(op) ? valueFor(type, text.trim()) : null });
          props.onClose();
        }}
      >
        <label className="field">
          Property
          <select
            value={id}
            onChange={(e) => {
              setId(e.target.value);
              setText("");
            }}
          >
            {props.fields.map((f) => (
              <option key={f.id} value={f.id}>
                {f.label}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          Condition
          <select value={op} onChange={(e) => setOp(e.target.value as Op)}>
            {ops.map((o) => (
              <option key={o} value={o}>
                {OP_LABEL[o]}
              </option>
            ))}
          </select>
        </label>
        {needsValue(op) && (
          <label className="field">
            Value
            {type === "checkbox" ? (
              <select value={text} onChange={(e) => setText(e.target.value)}>
                <option value="true">Yes</option>
                <option value="false">No</option>
              </select>
            ) : (
              <input
                type={type === "number" ? "number" : type === "date" || type === "datetime" ? "date" : "text"}
                value={text}
                spellCheck={false}
                onChange={(e) => setText(e.target.value)}
              />
            )}
          </label>
        )}
      </form>
    </Dialog>
  );
}
