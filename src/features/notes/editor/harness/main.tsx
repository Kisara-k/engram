// The note editor on the sample vault's tour note, without the app or the engine:
// `pnpm dev`, then open /src/features/notes/editor/harness/index.html.
import { useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import tour from "../../../../../scripts/sample-vault/Markdown tour.md?raw";
import { useStore } from "../../../../core/store";
import "../../../../design/index.css";
import { type EditorMode, MarkdownInput, NoteEditor, type NoteEditorHandle } from "../index.ts";

const files = Object.keys(import.meta.glob("../../../../../scripts/sample-vault/**/*.md"));
const notes = files.map((file) => {
  const path = file.slice(file.indexOf("sample-vault/") + "sample-vault/".length);
  const name = path.slice(path.lastIndexOf("/") + 1, -3);
  const folder = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
  return {
    path,
    name,
    folder,
    kind: "note",
    mtime: 0,
    words: 0,
    tags: [],
    aliases: [],
    excerpt: "",
    item: true,
  };
});

function Inputs() {
  const [instruction, setInstruction] = useState("");
  const [source, setSource] = useState("");
  const [sent, setSent] = useState("Nothing sent");

  return (
    <div className="harness-inputs">
      <MarkdownInput
        label="Instruction"
        className="harness-box"
        placeholder="Say what should be done. Enter sends, Shift+Enter starts a line."
        maxLines={6}
        value={instruction}
        onChange={setInstruction}
        onSubmit={(text) => {
          setSent(`Sent: ${JSON.stringify(text)}`);
          setInstruction("");
        }}
      />
      <MarkdownInput
        label="Source text"
        className="harness-box"
        placeholder="Paste a source. Ctrl+Enter sends."
        submitOnEnter={false}
        value={source}
        onChange={setSource}
        onSubmit={(text) => setSent(`Sent ${text.length} characters`)}
      />
      <MarkdownInput
        label="Answer"
        className="harness-box"
        value="Disabled input"
        disabled
        onChange={() => {}}
      />
      <output>{sent}</output>
    </div>
  );
}

function Harness() {
  const editor = useRef<NoteEditorHandle>(null);
  const [mode, setMode] = useState<EditorMode>("live");
  const [log, setLog] = useState("Not changed");
  const text = useRef(tour);
  const version = useRef(1);

  return (
    <div className="workspace harness">
      <div className="harness-bar">
        <button type="button" className="btn small" onClick={() => setMode("live")}>
          Live preview
        </button>
        <button type="button" className="btn small" onClick={() => setMode("source")}>
          Source
        </button>
        <button
          type="button"
          className="btn small"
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
      <div className="harness-columns">
        <div className="harness-body panel card flush">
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
        <Inputs />
      </div>
    </div>
  );
}

useStore.setState({
  listing: {
    files: [],
    notes,
    folders: [],
    tags: ["reference/markdown", "learning/memory", "a/b"].map((tag) => ({ tag, count: 1 })),
  },
  openTarget: async (target) => {
    document.title = `Follow ${target}`;
  },
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(<Harness />);
