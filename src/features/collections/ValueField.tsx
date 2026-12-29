// The input for a value typed into a dialog, by the type of its property. It holds text; `valueFor`
// turns it into the value.
import { optionsOf } from "../../design/options";
import { Select } from "../../theme-kit/ui/Combobox";
import { DateField } from "../../theme-kit/ui/DateField";
import { NumberField } from "../../theme-kit/ui/NumberField";
import type { ValueType } from "./state";

const YES_NO = optionsOf({ true: "Yes", false: "No" });

export function ValueField(props: { type: ValueType; text: string; onChange: (text: string) => void }) {
  const { type, text, onChange } = props;
  if (type === "checkbox")
    return <Select aria-label="Value" value={text} onChange={onChange} options={YES_NO} />;
  if (type === "date" || type === "datetime")
    return <DateField label="Value" value={text} onChange={onChange} />;
  if (type === "number")
    return (
      <NumberField
        aria-label="Value"
        optional
        decimals={10}
        value={text.trim() === "" || Number.isNaN(Number(text)) ? null : Number(text)}
        onChange={(next) => onChange(next === null ? "" : String(next))}
      />
    );
  return (
    <input
      className="input"
      aria-label="Value"
      value={text}
      spellCheck={false}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}
