// A cell being edited, with the input of its type. Importance has its two words to choose from.
import { useEffect, useRef } from "react";
import type { PropValue } from "../../../core/api";
import { PropInput } from "../../notes/properties/inputs";
import type { ValueType } from "../state";

export function CellEditor(props: {
  path: string;
  column: string;
  label: string;
  type: ValueType;
  value: PropValue | null;
  onCommit: (value: PropValue | null) => void;
  /** The editor was left; `back` when Escape or Enter asks for the cell again. */
  onDone: () => void;
}) {
  const select = useRef<HTMLSelectElement>(null);
  useEffect(() => select.current?.focus(), []);
  if (props.column === "importance")
    return (
      <select
        ref={select}
        className="prop-input"
        aria-label={props.label}
        value={String(props.value?.value ?? "")}
        onChange={(e) => {
          props.onCommit(e.target.value ? { type: "text", value: e.target.value } : null);
          props.onDone();
        }}
        onBlur={props.onDone}
        onKeyDown={(e) => e.key === "Escape" && props.onDone()}
      >
        <option value="">Not set</option>
        <option value="high">High</option>
        <option value="low">Low</option>
      </select>
    );
  return (
    <PropInput
      type={props.type}
      label={props.label}
      value={props.value}
      autoFocus
      onCommit={props.onCommit}
      onDone={props.onDone}
    />
  );
}
