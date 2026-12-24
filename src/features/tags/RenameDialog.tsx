// Renaming or merging a topic. It says how many notes will change before anything does.
import { useId, useState } from "react";
import { api, type TagNode } from "../../core/api";
import { errorMessage } from "../../core/api/app";
import { useStore } from "../../core/store";
import { Dialog } from "../../design/ui";

const notes = (count: number) => (count === 1 ? "1 note" : `${count} notes`);

export function RenameDialog(props: {
  node: TagNode;
  existing: (tag: string) => boolean;
  onRenamed: (to: string, result: { notes: number; request: number }) => void;
  onClose: () => void;
}) {
  const { node } = props;
  const form = useId();
  const [name, setName] = useState(node.tag);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const to = name.trim().replace(/^#/, "");
  const merge = to.toLowerCase() !== node.tag.toLowerCase() && props.existing(to);
  const submit = async () => {
    if (!to || to === node.tag || busy) return;
    setBusy(true);
    setError(null);
    try {
      // What is typed is written first, so that no open editor saves the old name back.
      await useStore.getState().flushAll();
      const result = await api.tagRename(node.tag, to);
      await useStore.getState().refresh();
      props.onRenamed(to, result);
      props.onClose();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={`Rename #${node.tag}`}
      narrow
      onClose={props.onClose}
      foot={
        <>
          <button type="button" className="btn ghost" onClick={props.onClose}>
            Cancel
          </button>
          <button type="submit" form={form} className="btn primary" disabled={!to || to === node.tag || busy}>
            {merge ? "Merge" : "Rename"}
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
        <label className="field">
          New name
          <input
            className="input"
            value={name}
            onChange={(e) => setName(e.target.value)}
            spellCheck={false}
          />
        </label>
        <p className="secondary">
          {notes(node.count)} will change
          {node.children.length > 0 ? ", with the topics nested below this one" : ""}.
          {merge ? ` #${to} already exists, so the two become one topic.` : ""}
        </p>
        {error && (
          <p className="error-text" role="alert">
            {error}
          </p>
        )}
      </form>
    </Dialog>
  );
}
