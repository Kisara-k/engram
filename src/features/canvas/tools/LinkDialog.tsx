// Asks for the address of a link card. A form, so Enter submits as the key's own action: submitting
// on keydown would close the dialog first and let the same Enter press whatever opened it.
import { useState, type FormEvent } from "react";
import { Dialog } from "../../../design/ui";

export function LinkDialog(props: { onSubmit: (text: string) => void; onClose: () => void }) {
  const [value, setValue] = useState("");
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!value.trim()) return;
    props.onClose();
    props.onSubmit(value);
  };
  return (
    <Dialog title="Add a link" onClose={props.onClose} narrow>
      <form className="canvas-link-form" onSubmit={submit}>
        <label className="field">
          Web address
          <input
            className="input"
            value={value}
            onChange={(e) => setValue(e.target.value)}
            spellCheck={false}
          />
        </label>
        <button type="submit" className="btn primary" disabled={!value.trim()}>
          Add link
        </button>
      </form>
    </Dialog>
  );
}
