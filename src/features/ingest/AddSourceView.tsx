// Add a source: files, pasted text and an instruction. It becomes a request like any other, so it
// shows in the Assistant with its progress and, unless told otherwise, a review.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { FileUp, Globe, LoaderCircle, Sparkles, X } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type Depth } from "../../core/api";
import { useStore } from "../../core/store";
import { IconButton } from "../../design/ui";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { loadRequests } from "../assistant/state";
import { MarkdownInput } from "../notes/editor";
import { ADD_SOURCE, openModels, useTaskProblem } from "../models/state";
import {
  addAddress,
  addFiles,
  asAddress,
  changeFile,
  changePasted,
  choiceOf,
  type Draft,
  initialDraft,
  partsOf,
  picked,
  readPasted,
  removeFile,
  stillReading,
  textKey,
  useDraft,
} from "./draft";
import { fileName } from "./files";
import { Found } from "./Found";
import { Notice } from "../../theme-kit/ui/Notice";
import "./ingest.css";

const DEPTHS: { value: Depth; label: string }[] = [
  { value: "key", label: "Key ideas" },
  { value: "normal", label: "Normal" },
  { value: "thorough", label: "Thorough" },
];
const DEPTH_HINTS: Record<Depth, string> = {
  key: "Only the few strongest ideas.",
  normal: "The ideas worth remembering, the best third ticked.",
  thorough: "Also smaller points, conditions and exceptions. More to look through.",
};

const patch = (p: Partial<Draft>) => useDraft.setState(p);

/** Reads the pasted text shortly after it stops changing. */
function usePastedPreview(draft: Draft) {
  const { text, title } = draft;
  useEffect(() => {
    if (!text.trim()) return patch({ pasted: null });
    if (useDraft.getState().pasted?.key === textKey({ text, title })) return;
    const wait = setTimeout(readPasted, 400);
    return () => clearTimeout(wait);
  }, [text, title]);
}

/** A web page by its address. It is opened only when asked for. */
function WebPage() {
  const [address, setAddress] = useState("");
  return (
    <form
      className="card inset"
      aria-label="Web page"
      onSubmit={(e) => {
        e.preventDefault();
        if (!address.trim()) return;
        addAddress(address);
        setAddress("");
      }}
    >
      <h3>Or add a web page</h3>
      <div className="line">
        <input
          className="input grow"
          aria-label="Web address"
          placeholder="https://"
          spellCheck={false}
          value={address}
          onChange={(e) => setAddress(e.target.value)}
        />
        <button type="submit" className="btn" disabled={!address.trim()}>
          <Globe aria-hidden /> Get page
        </button>
      </div>
      <p className="hint">
        Engram opens the page once, without your sign-ins, and shows its text here before anything is added.
      </p>
    </form>
  );
}

export function AddSourceView() {
  const draft = useDraft();
  const problem = useTaskProblem(ADD_SOURCE);
  const [busy, setBusy] = useState(false);
  const [over, setOver] = useState(false);
  const { fail, go } = useStore.getState();
  usePastedPreview(draft);
  const chosen = picked(draft);
  const several = chosen.length > 1;
  const together = several && draft.together;
  const added = together ? 1 : chosen.length;
  const reading = stillReading(draft);
  const pastedAddress = asAddress(draft.text);
  const parts = partsOf(chosen);
  const question = added > 1 ? "What should Engram do with them?" : "What should Engram do with it?";

  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over") setOver(true);
        else if (event.payload.type === "leave") setOver(false);
        else if (event.payload.type === "drop") {
          setOver(false);
          addFiles(event.payload.paths);
        }
      })
      .then((unlisten) => (live ? (stop = unlisten) : unlisten()));
    return () => {
      live = false;
      stop?.();
    };
  }, []);

  const choose = async () => {
    const paths = await pickFile({ multiple: true });
    if (paths) addFiles(paths);
  };

  const ready =
    problem === null &&
    draft.instruction.trim() !== "" &&
    !reading &&
    chosen.length > 0 &&
    chosen.every((c) => c.source.sections.length === 0 || c.edit.skipped.length < c.source.sections.length);

  const submit = async () => {
    setBusy(true);
    try {
      await useStore.getState().flushAll();
      const usesText = chosen.some((c) => c.file === null);
      const textFile = usesText ? await api.attachText(draft.title, draft.text) : "";
      const sources = chosen.map((c) => choiceOf(c, c.file ?? textFile));
      await api.requestSubmit(draft.instruction.trim(), [...new Set(sources.map((s) => s.file))], {
        sources,
        ...(together && { together: draft.wholeTitle.trim() || chosen[0].source.title }),
        ...(draft.depth !== "normal" && { depth: draft.depth }),
      });
      // Text that could not be added stays.
      const kept = usesText ? {} : { title: draft.title, text: draft.text, pasted: draft.pasted };
      useDraft.setState({ ...initialDraft, ...kept });
      await loadRequests();
      await go({ at: "assistant" });
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  return (
    <div className="main single">
      <section className="panel card flush add-source" aria-label="Add a source">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>Add a source</h2>
              <p>
                Give Engram files, a web page or text and say what you want from them. It compares each idea
                with your second brain and shows you what it would add before anything is written.
              </p>
            </div>

            {problem && (
              <Notice
                kind="warn"
                action={
                  <button type="button" className="btn small" onClick={openModels}>
                    Open Settings on Models
                  </button>
                }
              >
                {problem}
              </Notice>
            )}

            <div className={`drop ${over ? "over" : ""}`}>
              <FileUp aria-hidden />
              <div>
                <span>{draft.files.length > 0 ? "Drop more files here" : "Drop files here"}</span>
                <div className="hint">
                  Any file: a book, a PDF, subtitles, an export of chats, data. Engram keeps the formatted
                  text, not the file, and of a long source only the chapters read.
                </div>
              </div>
              <button type="button" className="btn" onClick={() => void choose()}>
                {draft.files.length > 0 ? "Add files" : "Choose files"}
              </button>
            </div>

            {draft.files.map((file) => (
              <div
                key={file.token}
                className="card inset"
                role="group"
                aria-label={file.address ?? fileName(file.path)}
              >
                <div className="line">
                  <h3 className="grow source-file" title={file.address ?? file.path}>
                    {file.address ?? fileName(file.path)}
                  </h3>
                  <IconButton
                    tiny
                    label={`Remove ${file.address ?? fileName(file.path)}`}
                    icon={<X aria-hidden />}
                    onClick={() => removeFile(file.path)}
                  />
                </div>
                <Found
                  name={file.address ? "The page" : fileName(file.path)}
                  entry={file}
                  titled
                  onChange={(change) => changeFile(file.path, change)}
                />
              </div>
            ))}

            <WebPage />

            <div className="card inset" role="group" aria-label="Pasted text">
              <h3>{draft.files.length > 0 ? "And pasted text" : "Or paste text"}</h3>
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
              {pastedAddress && (
                <div className="line">
                  <span className="secondary grow">This is a web address.</span>
                  <button
                    type="button"
                    className="btn small"
                    onClick={() => {
                      patch({ text: "", pasted: null });
                      addAddress(pastedAddress);
                    }}
                  >
                    <Globe aria-hidden /> Get the page instead
                  </button>
                </div>
              )}
              {draft.text.trim() && draft.pasted && draft.pasted.key !== textKey(draft) && (
                <p className="secondary line" role="status">
                  <LoaderCircle className="spin" aria-hidden /> Reading the pasted text
                </p>
              )}
              {draft.text.trim() && (
                <Found
                  name="the pasted text"
                  entry={draft.pasted ?? { found: null, chosen: [], edits: {} }}
                  titled={false}
                  onChange={changePasted}
                />
              )}
            </div>

            {several && (
              <div className="card inset">
                <label className="line">
                  <input
                    type="checkbox"
                    role="switch"
                    className="switch"
                    checked={draft.together}
                    onChange={(e) => patch({ together: e.target.checked })}
                  />
                  <span>These are parts of one source</span>
                </label>
                {draft.together && (
                  <label className="field">
                    Title of the whole source
                    <input
                      className="input"
                      value={draft.wholeTitle}
                      onChange={(e) => patch({ wholeTitle: e.target.value })}
                      placeholder={chosen[0].source.title}
                    />
                  </label>
                )}
              </div>
            )}

            <div className="card inset">
              <div className="field">
                <span>{question}</span>
                <MarkdownInput
                  className="input-box"
                  label={question}
                  submitOnEnter={false}
                  value={draft.instruction}
                  onChange={(instruction) => patch({ instruction })}
                  onSubmit={() => ready && !busy && void submit()}
                />
              </div>
              <div className="field">
                <span>How much to take</span>
                <ToggleBar
                  aria-label="How much to take"
                  options={DEPTHS}
                  value={draft.depth}
                  onChange={(depth) => patch({ depth })}
                />
                <span className="hint">{DEPTH_HINTS[draft.depth]}</span>
              </div>
            </div>

            <div className="sticky-foot card flush glass">
              <span className="hint grow">
                {parts > 1 && `About ${parts.toLocaleString()} parts will be read, several at a time. `}
                {added > 1 ? "The texts are" : "The text is"} sent to the model chosen for Add a source. Say
                "just add them" to skip the review.
              </span>
              <button
                type="button"
                className="btn primary"
                disabled={!ready || busy}
                onClick={() => void submit()}
              >
                {busy ? <LoaderCircle className="spin" aria-hidden /> : <Sparkles aria-hidden />}
                {added > 1 ? `Add ${added} sources` : "Add source"}
              </button>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
