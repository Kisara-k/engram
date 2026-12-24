// A cell being edited, with the input of its type. Importance has its two words to choose from.
import { useEffect, useRef } from "react";
import type { PropValue } from "../../../core/api";
import { PropInput } from "../../notes/properties/inputs";
import { optionsOf } from "../../../design/options";
import { Select } from "../../../theme-kit/ui/Combobox";
import type { ValueType } from "../state";

const IMPORTANCE = [{ value: "", label: "Not set" }, ...optionsOf({ high: "High", low: "Low" })];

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
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => box.current?.querySelector("button")?.focus(), []);
  if (props.column === "importance")
    return (
      <span
        ref={box}
        onBlur={props.onDone}
        // An open list closes itself first and keeps the key.
        onKeyDown={(e) => e.key === "Escape" && props.onDone()}
      >
        <Select
          className="quiet"
          aria-label={props.label}
          value={String(props.value?.value ?? "")}
          onChange={(value) => {
            props.onCommit(value ? { type: "text", value } : null);
            props.onDone();
          }}
          options={IMPORTANCE}
        />
      </span>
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
