// One input per property type. Each shows the value, and reports a new one when the user is done
// with it (Enter or leaving); Escape puts the old one back.
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { PropType, PropValue } from "../../../core/api";
import { Pill } from "../../../design/ui";

export interface InputProps {
  value: PropValue | null;
  onCommit: (value: PropValue) => void;
  /** The accessible name: the property's. */
  label: string;
  autoFocus?: boolean;
  /** Called when the field is left or Escape is pressed, changed or not. */
  onDone?: () => void;
}

const asText = (value: PropValue | null) =>
  value === null ? "" : Array.isArray(value.value) ? value.value.join(", ") : String(value.value);

/** A single-line field that commits once, when it is left or on Enter. */
function Field(
  props: InputProps & {
    type: "text" | "number" | "date" | "datetime-local";
    parse: (text: string) => PropValue | null;
  },
) {
  const stored = asText(props.value);
  const [text, setText] = useState(stored);
  const cancelled = useRef(false);
  useEffect(() => setText(stored), [stored]);

  const leave = () => {
    if (!cancelled.current && text !== stored) {
      const next = props.parse(text);
      if (next) props.onCommit(next);
      else setText(stored);
    }
    cancelled.current = false;
    props.onDone?.();
  };
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") e.currentTarget.blur();
    else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      cancelled.current = true;
      setText(stored);
      e.currentTarget.blur();
    }
  };
  return (
    <input
      className="prop-input"
      type={props.type}
      aria-label={props.label}
      value={text}
      placeholder="Empty"
      autoFocus={props.autoFocus}
      spellCheck={false}
      onChange={(e) => setText(e.target.value)}
      onBlur={leave}
      onKeyDown={onKeyDown}
    />
  );
}

export const TextInput = (props: InputProps) => (
  <Field {...props} type="text" parse={(value) => ({ type: "text", value })} />
);

export const NumberInput = (props: InputProps) => (
  <Field
    {...props}
    type="number"
    parse={(text) => {
      if (text.trim() === "") return { type: "text", value: "" };
      const value = Number(text);
      return Number.isFinite(value) ? { type: "number", value } : null;
    }}
  />
);

export const DateInput = (props: InputProps) => (
  <Field {...props} type="date" parse={(value) => ({ type: value ? "date" : "text", value })} />
);

export const DateTimeInput = (props: InputProps) => (
  <Field {...props} type="datetime-local" parse={(value) => ({ type: value ? "datetime" : "text", value })} />
);

export function CheckboxInput(props: InputProps) {
  return (
    <input
      type="checkbox"
      aria-label={props.label}
      autoFocus={props.autoFocus}
      checked={props.value?.value === true}
      onChange={(e) => props.onCommit({ type: "checkbox", value: e.target.checked })}
      onBlur={props.onDone}
    />
  );
}

/** Values as pills, with a field that adds one. */
function Values(props: InputProps & { type: "list" | "tags" }) {
  const { type, value, label } = props;
  const items =
    value === null ? [] : Array.isArray(value.value) ? value.value : asText(value) ? [asText(value)] : [];
  const [text, setText] = useState("");
  const commit = (next: string[]) => props.onCommit({ type, value: next });
  const add = () => {
    const item = type === "tags" ? text.trim().replace(/^#/, "") : text.trim();
    setText("");
    if (item && !items.includes(item)) commit([...items, item]);
  };
  return (
    <span
      className="prop-values"
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) props.onDone?.();
      }}
    >
      {items.map((item, i) => (
        <Pill
          key={item}
          size="note"
          removeLabel={`Remove ${item} from ${label}`}
          onRemove={() => commit(items.filter((_, j) => j !== i))}
        >
          {type === "tags" ? `#${item}` : item}
        </Pill>
      ))}
      <input
        className="prop-input prop-add-value"
        aria-label={`Add to ${label}`}
        value={text}
        placeholder={items.length === 0 ? "Empty" : "Add"}
        autoFocus={props.autoFocus}
        spellCheck={false}
        onChange={(e) => setText(e.target.value)}
        onBlur={add}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            add();
          } else if (e.key === "Backspace" && !text && items.length > 0) commit(items.slice(0, -1));
          else if (e.key === "Escape") {
            e.stopPropagation();
            setText("");
            e.currentTarget.blur();
          }
        }}
      />
    </span>
  );
}

export const ListInput = (props: InputProps) => <Values {...props} type="list" />;
export const TagsInput = (props: InputProps) => <Values {...props} type="tags" />;

export const INPUTS: Record<PropType, (props: InputProps) => React.ReactNode> = {
  text: TextInput,
  number: NumberInput,
  checkbox: CheckboxInput,
  date: DateInput,
  datetime: DateTimeInput,
  list: ListInput,
  tags: TagsInput,
};

export function PropInput(props: InputProps & { type: PropType }) {
  const Input = INPUTS[props.type];
  return <Input {...props} />;
}

export const TYPE_LABEL: Record<PropType, string> = {
  text: "Text",
  number: "Number",
  checkbox: "Checkbox",
  date: "Date",
  datetime: "Date and time",
  list: "List",
  tags: "Tags",
};
