// A new note of the owner's own writing: its name is all that is asked.
import { useId, useRef, useState } from "react";
import { useStore } from "../core/store";
import { Dialog } from "../design/ui";

export function NewNote() {
  const [name, setName] = useState("");
  const busy = useRef(false);
  const form = useId();
  const close = useRef(() => useStore.getState().set({ newNoteOpen: false })).current;

  const submit = async () => {
    if (!name.trim() || busy.current) return;
    busy.current = true;
    if ((await useStore.getState().createNote(name.trim())) !== null) close();
    busy.current = false;
  };

  return (
    <Dialog
      title="New note"
      onClose={close}
      narrow
      foot={
        <>
          <button type="button" className="btn ghost" onClick={close}>
            Cancel
          </button>
          <button type="submit" form={form} className="btn primary" disabled={!name.trim()}>
            Create
          </button>
        </>
      }
    >
      <form
        id={form}
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <label className="field">
          Name
          <input
            className="input"
            value={name}
            onChange={(e) => setName(e.target.value)}
            spellCheck={false}
          />
        </label>
      </form>
    </Dialog>
  );
}
