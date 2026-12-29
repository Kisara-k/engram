// Add a source: a file or pasted text and an instruction. It becomes a request like any other, so it
// shows in the Assistant with its progress and, unless told otherwise, a review.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { BookOpenText, FileUp, LoaderCircle, Sparkles, TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";
import { create } from "zustand";
import { api, type SourcePreview } from "../../core/api";
import { capitalised } from "../../core/kinds";
import { useStore } from "../../core/store";
import { loadRequests } from "../assistant/state";
import { MarkdownInput } from "../notes/editor";
import { ADD_SOURCE, ASSISTANT, openModels, useTaskProblem } from "../models/state";
import { EXTENSIONS, fileName } from "./files";
import { Chip } from "../../design/ui";
import { Select } from "../../theme-kit/ui/Combobox";
import "./ingest.css";

const INSTRUCTION =
  "Extract the key insights with relevant examples and action steps, and add them to my second brain.";

// Kept outside the component so that what was typed survives switching views.
interface Draft {
  file: string | null;
  title: string;
  text: string;
  instruction: string;
  /** "" tells the kind from the source. */
  kind: string;
  /** Sections left out of a long source. */
  skipped: string[];
}
const initial: Draft = {
  file: null,
  title: "",
  text: "",
  instruction: INSTRUCTION,
  kind: "",
  skipped: [],
};

/** Built-in types whose name alone says too little. */
const LABELS: Record<string, string> = { book: "Book or chapter", journal: "Journal entry" };
const typeLabel = (name: string) => LABELS[name] ?? capitalised(name);

/** What the source holds, looked at shortly after it stops changing. */
function usePreview(draft: Draft): SourcePreview | null {
  const [preview, setPreview] = useState<SourcePreview | null>(null);
  const { file, text, title } = draft;
  useEffect(() => {
    let alive = true;
    const wait = setTimeout(() => {
      if (!file && !text.trim()) return setPreview(null);
      api.sourcePreview(text.trim() ? null : file, text.trim() ? text : null, title).then(
        (found) => alive && setPreview(found),
        () => alive && setPreview(null),
      );
    }, 400);
    return () => {
      alive = false;
      clearTimeout(wait);
    };
  }, [file, text, title]);
  return preview;
}
const useDraft = create<Draft>(() => initial);
const patch = (p: Partial<Draft>) => useDraft.setState(p);

const fileStem = (path: string | null) => (path ? fileName(path).replace(/\.[^.]+$/, "") : "");

export function AddSourceView() {
  const types = useStore((s) => s.info?.settings.source_types) ?? [];
  const draft = useDraft();
  const sourceProblem = useTaskProblem(ADD_SOURCE);
  const assistantProblem = useTaskProblem(ASSISTANT);
  const problem = assistantProblem ?? sourceProblem;
  const [busy, setBusy] = useState(false);
  const [over, setOver] = useState(false);
  const { fail, go } = useStore.getState();
  const preview = usePreview(draft);
  const titles = preview?.sections.map((s) => s.title) ?? [];
  const chosen = titles.filter((t) => !draft.skipped.includes(t));

  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over") setOver(true);
        else if (event.payload.type === "leave") setOver(false);
        else if (event.payload.type === "drop") {
          setOver(false);
          const path = event.payload.paths[0];
          if (path) patch({ file: path, skipped: [] });
        }
      })
      .then((unlisten) => (live ? (stop = unlisten) : unlisten()));
    return () => {
      live = false;
      stop?.();
    };
  }, []);

  const choose = async () => {
    const path = await pickFile({ multiple: false, filters: [{ name: "Sources", extensions: EXTENSIONS }] });
    if (typeof path === "string") patch({ file: path, skipped: [] });
  };

  const ready =
    problem === null &&
    draft.instruction.trim() !== "" &&
    (draft.file !== null || draft.text.trim() !== "") &&
    (titles.length === 0 || chosen.length > 0);

  const submit = async () => {
    setBusy(true);
    try {
      await useStore.getState().flushAll();
      // With both, the text is what is read and the file is its original.
      const files = draft.file ? [draft.file] : [];
      if (draft.text.trim())
        files.push(await api.attachText(draft.title || fileStem(draft.file), draft.text));
      await api.requestSubmit(draft.instruction.trim(), files, {
        ...(draft.kind && { kind: draft.kind }),
        ...(chosen.length < titles.length && { sections: chosen }),
      });
      useDraft.setState(initial);
      await loadRequests();
      await go({ at: "assistant" });
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  return (
    <div className="main single">
      <section className="panel glass add-source" aria-label="Add a source">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>Add a source</h2>
              <p>
                Give Engram a chapter, transcript or article and say what you want from it. It compares each
                idea with your second brain and shows you what it would add before anything is written.
              </p>
            </div>

            {problem && (
              <div className="banner" role="status">
                <TriangleAlert aria-hidden />
                <span className="grow">{problem}</span>
                <button type="button" className="btn small" onClick={openModels}>
                  Open Settings on Models
                </button>
              </div>
            )}

            <div className={`drop ${over ? "over" : ""}`}>
              <FileUp aria-hidden />
              {draft.file ? (
                <Chip
                  title={draft.file}
                  removeLabel="Remove the file"
                  onRemove={() => patch({ file: null, skipped: [] })}
                >
                  <BookOpenText aria-hidden /> {fileName(draft.file)}
                </Chip>
              ) : (
                <div>
                  <span>Drop a file here</span>
                  <div className="hint">EPUB, PDF, Markdown, text, HTML, or subtitles (SRT, VTT)</div>
                </div>
              )}
              <button type="button" className="btn" onClick={() => void choose()}>
                {draft.file ? "Choose another file" : "Choose a file"}
              </button>
            </div>

            {
              <div className="card inset">
                <h3>{draft.file ? "Text of this file, if you have it" : "Or paste text"}</h3>
                {draft.file && (
                  <p className="hint">The text is read and linked to; the file is kept as its original.</p>
                )}
                <label className="field">
                  Title
                  <input
                    className="input"
                    value={draft.title}
                    onChange={(e) => patch({ title: e.target.value })}
                    placeholder="For example: Deep Work, chapter 1"
                  />
                </label>
                <div className="field">
                  <span>Text</span>
                  <MarkdownInput
                    className="input-box source-text"
                    label="Text"
                    submitOnEnter={false}
                    maxLines={14}
                    value={draft.text}
                    onChange={(text) => patch({ text })}
                    onSubmit={() => ready && !busy && void submit()}
                    placeholder="A chapter, an article, a video transcript. Markdown headings split it into sections."
                  />
                </div>
                {draft.text.trim() && (
                  <span className="hint">{draft.text.trim().split(/\s+/).length.toLocaleString()} words</span>
                )}
              </div>
            }

            <div className="card inset">
              <div className="field">
                <span>What should Engram do with it?</span>
                <MarkdownInput
                  className="input-box"
                  label="What should Engram do with it?"
                  submitOnEnter={false}
                  value={draft.instruction}
                  onChange={(instruction) => patch({ instruction })}
                  onSubmit={() => ready && !busy && void submit()}
                />
              </div>
              <div className="field source-kind">
                <span>Kind of source</span>
                <Select
                  aria-label="Kind of source"
                  value={draft.kind}
                  onChange={(kind) => patch({ kind })}
                  options={[
                    {
                      value: "",
                      label: preview
                        ? `Told from the source: ${typeLabel(preview.kind)}`
                        : "Told from the source",
                    },
                    ...types.map((t) => ({ value: t.name, label: typeLabel(t.name) })),
                  ]}
                />
              </div>
            </div>

            {titles.length > 1 && (
              <details className="card inset">
                <summary>
                  Sections to read: {chosen.length} of {titles.length}
                </summary>
                <div className="line">
                  <button type="button" className="btn ghost small" onClick={() => patch({ skipped: [] })}>
                    All
                  </button>
                  <button
                    type="button"
                    className="btn ghost small"
                    onClick={() => patch({ skipped: titles })}
                  >
                    None
                  </button>
                </div>
                <ul className="source-sections">
                  {preview!.sections.map((section, at) => (
                    <li key={at}>
                      <label>
                        <input
                          type="checkbox"
                          checked={!draft.skipped.includes(section.title)}
                          onChange={(e) =>
                            patch({
                              skipped: e.target.checked
                                ? draft.skipped.filter((t) => t !== section.title)
                                : [...draft.skipped, section.title],
                            })
                          }
                        />
                        <span>{section.title}</span>
                      </label>
                      <span className="count">{section.words.toLocaleString()} words</span>
                    </li>
                  ))}
                </ul>
              </details>
            )}

            <div className="sticky-foot glass">
              <span className="hint grow">
                The text is sent to the model chosen for Add a source. Say "just add them" to skip the review.
              </span>
              <button
                type="button"
                className="btn primary"
                disabled={!ready || busy}
                onClick={() => void submit()}
              >
                {busy ? <LoaderCircle className="spin" aria-hidden /> : <Sparkles aria-hidden />}
                Add source
              </button>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
