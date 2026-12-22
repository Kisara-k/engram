// Attaching a source to an instruction: a file, or text pasted into a dialog.
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { ClipboardPaste, Paperclip, X } from "lucide-react";
import { useState } from "react";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { Dialog } from "../../design/ui";
import { MarkdownInput } from "../notes/editor";
import { EXTENSIONS, fileName } from "../ingest/files";
import { useAssistant } from "./state";

const add = (path: string) => useAssistant.setState((s) => ({ files: [...new Set([...s.files, path])] }));

export function AttachButtons() {
  const [pasting, setPasting] = useState(false);
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");

  const choose = async () => {
    const path = await pickFile({ multiple: false, filters: [{ name: "Sources", extensions: EXTENSIONS }] });
    if (typeof path === "string") add(path);
  };
  const attach = async () => {
    try {
      add(await api.attachText(title, text));
      setTitle("");
      setText("");
      setPasting(false);
    } catch (e) {
      useStore.getState().fail(e);
    }
  };

  return (
    <>
      <button
        type="button"
        className="icon-button"
        aria-label="Attach a file"
        title="Attach a file"
        onClick={() => void choose()}
      >
        <Paperclip aria-hidden />
      </button>
      <button
        type="button"
        className="icon-button"
        aria-label="Attach pasted text"
        title="Attach pasted text"
        onClick={() => setPasting(true)}
      >
        <ClipboardPaste aria-hidden />
      </button>
      {pasting && (
        <Dialog
          title="Attach pasted text"
          onClose={() => setPasting(false)}
          foot={
            <>
              <button type="button" className="quiet-button" onClick={() => setPasting(false)}>
                Cancel
              </button>
              <button
                type="button"
                className="primary-button"
                disabled={!text.trim()}
                onClick={() => void attach()}
              >
                Attach
              </button>
            </>
          }
        >
          <label className="field">
            Title
            <input value={title} onChange={(e) => setTitle(e.target.value)} placeholder="Optional" />
          </label>
          <div className="field">
            <span>Text</span>
            <MarkdownInput
              className="input-box"
              label="Text"
              autoFocus
              submitOnEnter={false}
              maxLines={12}
              value={text}
              onChange={setText}
              onSubmit={() => void attach()}
            />
          </div>
        </Dialog>
      )}
    </>
  );
}

export function AttachedFiles() {
  const files = useAssistant((s) => s.files);
  if (files.length === 0) return null;
  return (
    <div className="row wrap" aria-label="Attached">
      {files.map((path) => (
        <span key={path} className="chip" title={path}>
          {fileName(path)}
          <button
            type="button"
            className="icon-button tiny"
            aria-label={`Remove ${fileName(path)}`}
            onClick={() => useAssistant.setState((s) => ({ files: s.files.filter((f) => f !== path) }))}
          >
            <X aria-hidden />
          </button>
        </span>
      ))}
    </div>
  );
}
