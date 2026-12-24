// One input per property type. Each shows the value, and reports a new one when the user is done
// with it (Enter or leaving); Escape puts the old one back.
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { PropType, PropValue } from "../../../core/api";
import { Pencil } from "lucide-react";
import { useStore } from "../../../core/store";
import { Chip, IconButton, Pill } from "../../../design/ui";
import { DateField } from "../../../theme-kit/ui/DateField";
import { TimeField } from "../../../theme-kit/ui/TimeField";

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

/** A value that is nothing but a link to a note. */
const LINK = /^\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|([^\]]+))?\]\]$/;

function LinkChip({ link }: { link: RegExpExecArray }) {
  return <Chip onClick={() => void useStore.getState().openTarget(link[1], "")}>{link[2] ?? link[1]}</Chip>;
}

/** A date or time in words. */
function written(text: string, time: boolean): string {
  const [y, m, d, hour = 0, minute = 0] = text.split(/[-T:]/).map(Number);
  const at = new Date(y, m - 1, d, hour, minute);
  if (Number.isNaN(at.getTime())) return text;
  return at.toLocaleString(undefined, { dateStyle: "medium", ...(time && { timeStyle: "short" }) });
}

/** A single-line field that commits once, when it is left or on Enter. */
function Field(
  props: InputProps & {
    decimal?: boolean;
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
      className="input quiet"
      inputMode={props.decimal ? "decimal" : undefined}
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

/** A link reads as its chip, with the text a press away. */
export function TextInput(props: InputProps) {
  const [editing, setEditing] = useState(false);
  const link = LINK.exec(asText(props.value).trim());
  if (link && !editing && !props.autoFocus)
    return (
      <span className="prop-shown">
        <LinkChip link={link} />
        <IconButton
          tiny
          className="reveal"
          label={`Edit ${props.label}`}
          icon={<Pencil aria-hidden />}
          onClick={() => setEditing(true)}
        />
      </span>
    );
  return (
    <Field
      {...props}
      autoFocus={props.autoFocus || editing}
      onDone={() => {
        setEditing(false);
        props.onDone?.();
      }}
      parse={(value) => ({ type: "text", value })}
    />
  );
}

/** Any number at any precision, saved once when it is left; the kit's number field rounds and reports every key. */
export const NumberInput = (props: InputProps) => (
  <Field
    {...props}
    decimal
    parse={(text) => {
      if (text.trim() === "") return { type: "text", value: "" };
      const value = Number(text);
      return Number.isFinite(value) ? { type: "number", value } : null;
    }}
  />
);

/** The kit's date field, and its time field beside it; reports once, when both are left. */
function DateEditor(props: InputProps & { time: boolean }) {
  const stored = asText(props.value);
  const box = useRef<HTMLSpanElement>(null);
  const [day = "", hour = ""] = stored.split("T");
  const [shown, setShown] = useState({ day, time: hour.slice(0, 5) });
  // The fields report while they are being left, before the state is drawn again.
  const latest = useRef(shown);
  const kept = useRef(shown);
  const change = (part: Partial<typeof shown>) => {
    latest.current = { ...latest.current, ...part };
    setShown(latest.current);
  };
  useEffect(() => {
    if (props.autoFocus) box.current?.querySelector("input")?.focus();
  }, [props.autoFocus]);

  const leave = (keep: boolean) => {
    if (!keep) change(kept.current);
    const now = latest.current;
    if (now.day !== kept.current.day || now.time !== kept.current.time) {
      kept.current = now;
      const value = now.day && props.time ? `${now.day}T${now.time || "00:00"}` : now.day;
      props.onCommit({ type: value ? (props.time ? "datetime" : "date") : "text", value });
    }
    props.onDone?.();
  };
  return (
    <span
      ref={box}
      className="prop-dates"
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) leave(true);
      }}
      onKeyDown={(e) => {
        const target = e.target as HTMLInputElement;
        // The calendar has its own keys.
        if (target.closest("[popover]")) return;
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          leave(false);
        } else if (e.key === "Enter" && target.tagName === "INPUT") {
          // After the field has said whether it is a date.
          window.setTimeout(() => {
            if (!box.current?.querySelector('[aria-invalid="true"]')) leave(true);
          });
        }
      }}
    >
      <DateField label={props.label} value={shown.day} onChange={(next) => change({ day: next })} />
      {props.time && (
        <TimeField
          aria-label={`Time of ${props.label}`}
          value={shown.time}
          onChange={(next) => change({ time: next })}
        />
      )}
    </span>
  );
}

/** A date reads as words until it is chosen. */
function Dated(props: InputProps & { time: boolean }) {
  const [editing, setEditing] = useState(false);
  const stored = asText(props.value);
  if (stored && !editing && !props.autoFocus)
    return (
      <button type="button" className="prop-input prop-shown" onClick={() => setEditing(true)}>
        <span className="sr-only">{props.label}: </span>
        {written(stored, props.time)}
      </button>
    );
  return (
    <DateEditor
      {...props}
      autoFocus={props.autoFocus || editing}
      onDone={() => {
        setEditing(false);
        props.onDone?.();
      }}
    />
  );
}

export const DateInput = (props: InputProps) => <Dated {...props} time={false} />;
export const DateTimeInput = (props: InputProps) => <Dated {...props} time />;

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
      {items.map((item, i) => {
        const remove = {
          removeLabel: `Remove ${item} from ${label}`,
          onRemove: () => commit(items.filter((_, j) => j !== i)),
        };
        if (type === "tags")
          return (
            <Pill key={item} size="note" {...remove}>
              #{item}
            </Pill>
          );
        // Only tags are pills; a list's values are quiet chips, a link among them by its name.
        const link = LINK.exec(item.trim());
        return (
          <Chip key={item} {...remove}>
            {link ? (link[2] ?? link[1]) : item}
          </Chip>
        );
      })}
      <input
        className="input quiet prop-add-value"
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
