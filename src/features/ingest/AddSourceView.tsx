// Add a source: a file or pasted text and an instruction. It becomes a request like any other, so it
// shows in the Assistant with its progress and, unless told otherwise, a review.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { BookOpenText, FileUp, LoaderCircle, Sparkles, TriangleAlert, X } from "lucide-react";
import { useEffect, useState } from "react";
import { create } from "zustand";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { loadRequests } from "../assistant/state";
import { MarkdownInput } from "../notes/editor";
import { ADD_SOURCE, ASSISTANT, openModels, useTaskProblem } from "../models/state";
import { EXTENSIONS, fileName } from "./files";
import "./ingest.css";

const INSTRUCTION =
  "Extract the key insights with relevant examples and action steps, and add them to my second brain.";

// Kept outside the component so that what was typed survives switching views.
interface Draft {
  file: string | null;
  title: string;
  text: string;
  instruction: string;
}
const initial: Draft = { file: null, title: "", text: "", instruction: INSTRUCTION };
const useDraft = create<Draft>(() => initial);
const patch = (p: Partial<Draft>) => useDraft.setState(p);

export function AddSourceView() {
  const draft = useDraft();
  const sourceProblem = useTaskProblem(ADD_SOURCE);
  const assistantProblem = useTaskProblem(ASSISTANT);
  const problem = assistantProblem ?? sourceProblem;
  const [busy, setBusy] = useState(false);
  const [over, setOver] = useState(false);
  const { fail, go } = useStore.getState();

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
          if (path) patch({ file: path });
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
    if (typeof path === "string") patch({ file: path });
  };

  const ready =
    problem === null && draft.instruction.trim() !== "" && (draft.file !== null || draft.text.trim() !== "");

  const submit = async () => {
    setBusy(true);
    try {
      await useStore.getState().flushAll();
      const file = draft.file ?? (await api.attachText(draft.title, draft.text));
      await api.requestSubmit(draft.instruction.trim(), [file]);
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
                <button type="button" className="soft-button small" onClick={openModels}>
                  Open Settings on Models
                </button>
              </div>
            )}

            <div className={`drop ${over ? "over" : ""}`}>
              <FileUp aria-hidden />
              {draft.file ? (
                <span className="chip" title={draft.file}>
                  <BookOpenText aria-hidden /> {fileName(draft.file)}
                  <button
                    type="button"
                    className="icon-button tiny"
                    aria-label="Remove the file"
                    onClick={() => patch({ file: null })}
                  >
                    <X aria-hidden />
                  </button>
                </span>
              ) : (
                <div>
                  <b>Drop a file here</b>
                  <div className="hint">EPUB, PDF, Markdown, text, HTML, or subtitles (SRT, VTT)</div>
                </div>
              )}
              <button type="button" className="soft-button" onClick={() => void choose()}>
                {draft.file ? "Choose another file" : "Choose a file"}
              </button>
            </div>

            {!draft.file && (
              <div className="card">
                <h3>Or paste text</h3>
                <label className="field">
                  Title
                  <input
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
            )}

            <div className="card">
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
              <div className="row">
                <span className="hint grow">
                  The text is sent to the model chosen for Add a source. Say "just add them" to skip the
                  review.
                </span>
                <button
                  type="button"
                  className="primary-button"
                  disabled={!ready || busy}
                  onClick={() => void submit()}
                >
                  {busy ? <LoaderCircle className="spin" aria-hidden /> : <Sparkles aria-hidden />}
                  Add source
                </button>
              </div>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
