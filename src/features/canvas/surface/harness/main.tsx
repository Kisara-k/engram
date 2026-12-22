// Dev page for the canvas alone, on the sample vault, with a file held in memory instead of the
// engine. `pnpm dev`, then /src/features/canvas/surface/harness/index.html
// The note and image pickers, the headings and "new note" stand in for what the shell will wire.
// Query: ?file=empty | broken | many (&n=300)
import { StrictMode, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import image from "../../../../../scripts/sample-vault/Attachments/landscape.png";
import sample from "../../../../../scripts/sample-vault/Map.canvas?raw";
import "../../../../design/tokens.css";
import "../../../../design/base.css";
import "../../../../design/controls.css";
import { Dialog } from "../../../../design/ui";
import { CanvasView, type CanvasHandle } from "../../CanvasView";
import { serializeCanvas, type CanvasNode } from "../../model";

const notes = import.meta.glob<string>("../../../../../scripts/sample-vault/**/*.md", {
  query: "?raw",
  import: "default",
  eager: true,
});

const params = new URLSearchParams(window.location.search);

function many(count: number) {
  const columns = Math.ceil(Math.sqrt(count));
  const nodes: CanvasNode[] = Array.from({ length: count }, (_, i) => ({
    id: `n${i}`,
    type: "text",
    x: (i % columns) * 300,
    y: Math.floor(i / columns) * 160,
    width: 260,
    height: 120,
    color: i % 7 ? undefined : "4",
    text: `Card ${i + 1}\nSome text on a card, long enough to wrap onto a second line.`,
  }));
  const edges = nodes.slice(1).map((n, i) => ({ id: `e${i}`, fromNode: `n${i}`, toNode: n.id }));
  return serializeCanvas({ nodes, edges });
}

const file = params.get("file");
const disk = {
  text:
    file === "empty"
      ? "{}"
      : file === "broken"
        ? "# Not a canvas"
        : file === "many"
          ? many(Number(params.get("n") ?? 200))
          : sample,
  failing: false,
  saves: [] as { label: string; text: string }[],
};
// Read by walks in the browser console.
Object.assign(window, { harness: disk });

const load = async () => disk.text;
const save = async (_path: string, text: string, label: string) => {
  if (disk.failing) throw new Error("The file changed since it was read.");
  disk.text = text;
  disk.saves.push({ label, text });
};
const ROOT = "../../../../../scripts/sample-vault/";
const text: Record<string, string> = Object.fromEntries(
  Object.entries(notes).map(([key, value]) => [key.slice(ROOT.length), value]),
);
const headingsOf = async (path: string) =>
  [...(text[path] ?? "").matchAll(/^#{1,6}\s+(.+?)\s*$/gm)].map((m) => m[1]);
const createNote = async (body: string) => {
  const first = body.split("\n").find((line) => line.trim()) ?? "Untitled";
  const path = `Ideas/${first.replace(/[^\p{L}\p{N} ]/gu, "").trim() || "Untitled"}.md`;
  text[path] = body;
  return path;
};
const readNote = async (path: string, subpath?: string) => {
  const source = text[path];
  if (source === undefined) return null;
  let body = source.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n/, "");
  const heading = subpath?.replace(/^#/, "");
  if (heading) body = body.slice(Math.max(body.indexOf(`# ${heading}`), 0));
  const title = path.slice(path.lastIndexOf("/") + 1, -3);
  const excerpt = body
    .replace(/^\s*#.*\r?\n/, "")
    .replace(/\[\[([^\]|]*\|)?([^\]]*)\]\]/g, "$2")
    .replace(/[#*_`>]/g, "")
    .trim()
    .slice(0, 400);
  return { title, excerpt };
};

type Picking = { title: string; choices: string[]; done: (choice: string | null) => void };

function Harness() {
  const [picking, setPicking] = useState<Picking | null>(null);
  const pick = (title: string, choices: string[]) =>
    new Promise<string | null>((resolve) =>
      setPicking({
        title,
        choices,
        done: (choice) => {
          setPicking(null);
          resolve(choice);
        },
      }),
    );
  const [revision, setRevision] = useState(0);
  const [log, setLog] = useState("");
  const canvas = useRef<CanvasHandle>(null);
  const [mounted, setMounted] = useState(true);
  return (
    <div className="workspace harness">
      <div className="harness-bar">
        <button
          type="button"
          className="quiet-button"
          onClick={() => {
            disk.text = disk.text.replace("Basics", "Changed outside");
            setRevision((r) => r + 1);
          }}
        >
          Change the file outside
        </button>
        <button type="button" className="quiet-button" onClick={() => setRevision((r) => r + 1)}>
          Report a change
        </button>
        <label>
          <input type="checkbox" onChange={(e) => (disk.failing = e.target.checked)} /> Saving fails
        </label>
        <button
          type="button"
          className="quiet-button"
          onClick={() =>
            void canvas.current?.flush().then(
              () => setLog("flushed"),
              (e: Error) => setLog(`flush failed: ${e.message}`),
            )
          }
        >
          Flush
        </button>
        <button type="button" className="quiet-button" onClick={() => setMounted(!mounted)}>
          Close or reopen
        </button>
        <span className="hint">{log}</span>
      </div>
      <div className="harness-stage">
        {mounted && (
          <CanvasView
            ref={canvas}
            path="Map.canvas"
            load={load}
            save={save}
            revision={revision}
            readNote={readNote}
            imageUrl={(path) => (path === "Attachments/landscape.png" ? image : null)}
            onOpenNote={(path) => setLog(`open note ${path}`)}
            onOpenLink={(url) => setLog(`open link ${url}`)}
            pickNote={() => pick("Add a note", Object.keys(text).sort())}
            pickImage={() => pick("Add an image", ["Attachments/landscape.png"])}
            headingsOf={headingsOf}
            createNote={createNote}
          />
        )}
      </div>
      {picking && (
        <Dialog title={picking.title} onClose={() => picking.done(null)} narrow>
          {picking.choices.map((choice, i) => (
            <button
              key={choice}
              type="button"
              className="quiet-button"
              data-autofocus={i === 0 || undefined}
              onClick={() => picking.done(choice)}
            >
              {choice}
            </button>
          ))}
        </Dialog>
      )}
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Harness />
  </StrictMode>,
);
