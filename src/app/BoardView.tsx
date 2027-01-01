// A board: the canvas wired to the engine, the store's surfaces and the pickers its tools ask for.
import { convertFileSrc } from "@tauri-apps/api/core";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../core/api";
import { kindAt, NOTES_FOLDER, useStore } from "../core/store";
import { titleOf } from "../core/text";
import { CanvasView, type CanvasHandle, type NotePreview } from "../features/canvas/CanvasView";
import { NotePicker } from "./NotePicker";
import { toast } from "../theme-kit/ui/toast";

const IMAGES = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif"];
const EXCERPT = 400;

const nameOf = (path: string) => path.replace(/^.*\//, "").replace(/\.(md|canvas)$/i, "");

async function readNote(file: string, subpath?: string): Promise<NotePreview | null> {
  if (!/\.md$/i.test(file)) return null;
  try {
    const section = await api.section(file, subpath?.replace(/^#/, "") ?? null, EXCERPT);
    const name = nameOf(file);
    let excerpt = section.text.replace(/^---\n[\s\S]*?\n---\n/, "").trim();
    // The card's own title already says the name, or the section asked for.
    const heading = /^#+[ \t]+(.*)(\n|$)/.exec(excerpt);
    if (heading && [name, subpath?.replace(/^#/, "")].includes(heading[1].trim()))
      excerpt = excerpt.slice(heading[0].length).trim();
    const kind = kindAt(useStore.getState().listing, file);
    return { title: titleOf(name, kind), excerpt, kind };
  } catch {
    return null;
  }
}

/** The path inside the second brain of a file chosen on disk, or null when it lies outside. */
export function insideBrain(root: string, chosen: string): string | null {
  const base = root.replace(/[\\/]+$/, "").replace(/\\/g, "/");
  const file = chosen.replace(/\\/g, "/");
  return file.toLowerCase().startsWith(`${base.toLowerCase()}/`) ? file.slice(base.length + 1) : null;
}

export function BoardView(props: { path: string }) {
  const { path } = props;
  const revision = useStore((s) => s.revision);
  const canvas = useRef<CanvasHandle>(null);
  const hash = useRef<string | null>(null);
  const [id] = useState(() => Symbol("board"));
  const [picking, setPicking] = useState<((path: string | null) => void) | null>(null);

  useEffect(
    () =>
      useStore.getState().register({
        id,
        path,
        flush: () => canvas.current?.flush() ?? Promise.resolve(),
      }),
    [id, path],
  );

  const load = useCallback(async (file: string) => {
    const doc = await api.itemRead(file);
    hash.current = doc.hash;
    return doc.content;
  }, []);
  const save = useCallback(async (file: string, content: string, label: string) => {
    hash.current = (await api.itemSave(file, content, hash.current, label)).hash;
  }, []);

  const pickNote = useCallback(
    () =>
      new Promise<string | null>((resolve) => {
        setPicking(() => (chosen: string | null) => {
          setPicking(null);
          resolve(chosen);
        });
      }),
    [],
  );
  const pickImage = useCallback(async () => {
    const { info } = useStore.getState();
    const root = info?.brain?.root ?? "";
    const chosen = await pickFile({
      defaultPath: root,
      filters: [{ name: "Images", extensions: IMAGES }],
    });
    if (typeof chosen !== "string") return null;
    const inside = insideBrain(root, chosen);
    if (inside === null) toast("Choose an image inside your second brain.", "error");
    return inside;
  }, []);
  const headingsOf = useCallback(
    async (file: string) => (await api.connections(file)).headings.map((h) => h.text),
    [],
  );
  const createNote = useCallback(async (text: string) => {
    const { refresh, fail } = useStore.getState();
    const first = text
      .split("\n")[0]
      .replace(/[#*_`[\]\\/:?"<>|^]/g, "")
      .trim();
    try {
      const created = await api.create(NOTES_FOLDER, first.slice(0, 60) || "Card", { content: text });
      await refresh();
      return created;
    } catch (e) {
      fail(e);
      return null;
    }
  }, []);

  return (
    <div className="main single">
      <section className="panel card flush" aria-label="Board">
        <header className="panel-head board-head">
          <h2 className="view-title truncate">{nameOf(path)}</h2>
        </header>
        <div className="board-body">
          <CanvasView
            ref={canvas}
            path={path}
            load={load}
            save={save}
            revision={revision}
            readNote={readNote}
            imageUrl={(file) => convertFileSrc(file, "vault")}
            onOpenNote={(file) => void useStore.getState().openPeek(file)}
            onOpenLink={(url) => void openUrl(url).catch(useStore.getState().fail)}
            onShowFolder={() => {
              const { info, fail } = useStore.getState();
              const file = `${info?.brain?.root ?? ""}\\${path.replace(/\//g, "\\")}`;
              void revealItemInDir(file).catch(fail);
            }}
            pickNote={pickNote}
            pickImage={pickImage}
            headingsOf={headingsOf}
            createNote={createNote}
          />
        </div>
      </section>
      {picking && <NotePicker onPick={picking} />}
    </div>
  );
}
