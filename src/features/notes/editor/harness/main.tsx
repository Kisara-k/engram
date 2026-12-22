// The note editor on the sample vault's tour note, without the app or the engine:
// `pnpm dev`, then open /src/features/notes/editor/harness/index.html.
import { useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import tour from "../../../../../scripts/sample-vault/Markdown tour.md?raw";
import { useStore } from "../../../../core/store";
import "../../../../design/app.css";
import { type EditorMode, NoteEditor, type NoteEditorHandle } from "../index.ts";

const files = Object.keys(import.meta.glob("../../../../../scripts/sample-vault/**/*.md"));
const notes = files.map((file) => {
  const path = file.slice(file.indexOf("sample-vault/") + "sample-vault/".length);
  const name = path.slice(path.lastIndexOf("/") + 1, -3);
  const folder = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
  return { path, name, folder, kind: "note", mtime: 0, words: 0, tags: [], excerpt: "" };
});

function Harness() {
  const editor = useRef<NoteEditorHandle>(null);
  const [mode, setMode] = useState<EditorMode>("live");
  const [log, setLog] = useState("Not changed");
  const text = useRef(tour);
  const version = useRef(1);

  return (
    <div className="workspace harness">
      <div className="harness-bar">
        <button type="button" className="soft-button small" onClick={() => setMode("live")}>
          Live preview
        </button>
        <button type="button" className="soft-button small" onClick={() => setMode("source")}>
          Source
        </button>
        <button
          type="button"
          className="soft-button small"
          onClick={() => {
            const next = text.current.replace("type: note", "type: idea") + "\nAdded from outside.\n";
            editor.current?.applyText(next, `v${++version.current}`);
            text.current = next;
          }}
        >
          Apply an outside change
        </button>
        <span role="status">{log}</span>
      </div>
      <div className="harness-body panel glass">
        <NoteEditor
          ref={editor}
          path="Markdown tour.md"
          text={tour}
          hash="v1"
          mode={mode}
          onChange={(next, base) => {
            text.current = next;
            setLog(`Changed: ${next.length} characters on ${base}`);
          }}
          onSaved={(hash) => setLog(`Shows saved version ${hash}`)}
        />
      </div>
    </div>
  );
}

useStore.setState({
  listing: {
    notes,
    folders: [],
    tags: ["reference/markdown", "learning/memory", "a/b"].map((tag) => ({ tag, count: 1 })),
  },
  openTarget: async (target) => {
    document.title = `Follow ${target}`;
  },
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(<Harness />);
