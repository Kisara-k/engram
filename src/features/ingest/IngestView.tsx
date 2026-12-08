// Ingest: add a source, choose its sections, let the model extract ideas, review them, add them to the vault.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { BookOpenText, Check, FileUp, LoaderCircle, Sparkles, Square, TriangleAlert, X } from "lucide-react";
import { useEffect, useState } from "react";
import { create } from "zustand";
import {
  api,
  events,
  subscribe,
  type ApplyReport,
  type DocOutline,
  type Idea,
  type JobView,
  type Proposal,
} from "../../core/api";
import { useStore } from "../../core/store";

const KINDS = ["book", "article", "paper", "transcript", "video", "podcast", "course", "text"];
const EXTENSIONS = ["txt", "md", "markdown", "srt", "vtt", "html", "htm", "epub", "pdf"];

// Kept outside the component so a running extraction and its review survive switching views.
interface IngestState {
  outline: DocOutline | null;
  picked: number[];
  title: string;
  author: string;
  kind: string;
  guidance: string;
  job: JobView | null;
  proposal: Proposal | null;
  report: ApplyReport | null;
  busy: boolean;
}
const initial: IngestState = {
  outline: null,
  picked: [],
  title: "",
  author: "",
  kind: "book",
  guidance: "",
  job: null,
  proposal: null,
  report: null,
  busy: false,
};
const useIngest = create<IngestState>(() => initial);
const patch = (p: Partial<IngestState>) => useIngest.setState(p);

async function preview(source: { path?: string; title?: string; text?: string }) {
  patch({ busy: true });
  try {
    const outline = await api.ingestPreview(source);
    // Front and back matter is usually short; long sections are preselected.
    const picked = outline.sections
      .map((s, i) => (s.words >= 150 || outline.sections.length <= 3 ? i : -1))
      .filter((i) => i >= 0);
    patch({
      outline,
      picked,
      title: outline.title,
      author: outline.author ?? "",
      kind: outline.kind,
      report: null,
    });
  } catch (e) {
    useStore.getState().fail(e);
  } finally {
    patch({ busy: false });
  }
}

export function IngestView() {
  const s = useIngest();
  const aiReady = useStore((st) => st.info?.ai_ready ?? false);
  const { fail, toast, refresh, open, set } = useStore.getState();
  const [paste, setPaste] = useState({ title: "", text: "" });
  const [over, setOver] = useState(false);

  useEffect(
    () =>
      subscribe(
        events.ingestProgress((job) => {
          if (useIngest.getState().job?.id === job.id) patch({ job, proposal: job.proposal });
        }),
      ),
    [],
  );

  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (useStore.getState().view !== "ingest") return;
        if (event.payload.type === "over") setOver(true);
        else if (event.payload.type === "leave") setOver(false);
        else if (event.payload.type === "drop") {
          setOver(false);
          const path = event.payload.paths[0];
          if (path && !useIngest.getState().job) void preview({ path });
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
    if (typeof path === "string") await preview({ path });
  };

  const start = async () => {
    if (!s.outline) return;
    try {
      const job = await api.ingestStart({
        doc_id: s.outline.doc_id,
        sections: [...s.picked].sort((a, b) => a - b),
        title: s.title,
        author: s.author.trim() || null,
        kind: s.kind,
        guidance: s.guidance.trim() || null,
      });
      patch({ job, proposal: job.proposal });
    } catch (e) {
      fail(e);
    }
  };

  const discard = async () => {
    if (s.job) await api.ingestDiscard(s.job.id).catch(() => {});
    patch({ ...initial });
  };

  const editIdea = (si: number, ii: number, change: Partial<Idea>) => {
    if (!s.proposal) return;
    const sections = s.proposal.sections.map((section, a) =>
      a !== si
        ? section
        : { ...section, ideas: section.ideas.map((idea, b) => (b !== ii ? idea : { ...idea, ...change })) },
    );
    patch({ proposal: { ...s.proposal, sections } });
  };
  const setAll = (accepted: boolean) => {
    if (!s.proposal) return;
    patch({
      proposal: {
        ...s.proposal,
        sections: s.proposal.sections.map((section) => ({
          ...section,
          ideas: section.ideas.map((i) => ({ ...i, accepted })),
        })),
      },
    });
  };

  const apply = async () => {
    if (!s.job || !s.proposal) return;
    patch({ busy: true });
    try {
      const report = await api.ingestApply(s.job.id, s.proposal);
      await refresh();
      patch({ ...initial, report });
      toast(`Added ${report.ideas.length} ideas to the vault.`, "ok");
    } catch (e) {
      fail(e);
    } finally {
      patch({ busy: false });
    }
  };

  const running = s.job?.status === "running";
  const accepted =
    s.proposal?.sections.reduce((n, sec) => n + sec.ideas.filter((i) => i.accepted).length, 0) ?? 0;
  const total = s.proposal?.sections.reduce((n, sec) => n + sec.ideas.length, 0) ?? 0;
  const words = s.outline ? s.picked.reduce((n, i) => n + (s.outline!.sections[i]?.words ?? 0), 0) : 0;

  return (
    <div className="main single">
      <section className="panel glass" aria-label="Ingest">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>Ingest a source</h2>
              <p>
                Give Engram a chapter, transcript or article. It writes a summary and one note per idea,
                linked to the source, to shared concepts and to notes you already have. You review everything
                before it is added.
              </p>
            </div>

            {!aiReady && (
              <div className="banner" style={{ margin: 0 }} role="status">
                <TriangleAlert aria-hidden />
                <span className="grow">
                  Ingesting needs an AI model. You can still load a source to see its sections.
                </span>
                <button
                  type="button"
                  className="soft-button small"
                  onClick={() => set({ settingsOpen: true })}
                >
                  Open Settings
                </button>
              </div>
            )}

            {s.report && (
              <div className="card">
                <div className="card-head">
                  <Check aria-hidden style={{ color: "var(--accent)" }} />
                  <h3 className="grow">
                    Added {s.report.ideas.length} ideas
                    {s.report.concepts_created.length > 0 &&
                      ` and ${s.report.concepts_created.length} new concepts`}
                  </h3>
                  <button
                    type="button"
                    className="primary-button small"
                    onClick={() => open(s.report!.source)}
                  >
                    Open the source note
                  </button>
                </div>
                <div className="idea-foot">
                  {s.report.ideas.map((path) => (
                    <button key={path} type="button" className="chip" onClick={() => open(path)}>
                      {path.split("/").pop()!.replace(/\.md$/, "")}
                    </button>
                  ))}
                </div>
              </div>
            )}

            {!s.outline && !s.job && (
              <>
                <div className={`drop ${over ? "over" : ""}`}>
                  <FileUp aria-hidden />
                  <div>
                    <b>Drop a file here</b>
                    <div className="hint">EPUB, PDF, Markdown, text, HTML, or subtitles (SRT, VTT)</div>
                  </div>
                  <button type="button" className="primary-button" disabled={s.busy} onClick={choose}>
                    {s.busy ? <LoaderCircle className="spin" aria-hidden /> : <BookOpenText aria-hidden />}
                    Choose a file
                  </button>
                </div>
                <div className="card">
                  <h3>Or paste text</h3>
                  <label className="field">
                    Title
                    <input
                      value={paste.title}
                      onChange={(e) => setPaste({ ...paste, title: e.target.value })}
                      placeholder="For example: Deep Work, chapter 1"
                    />
                  </label>
                  <label className="field">
                    Text
                    <textarea
                      rows={7}
                      value={paste.text}
                      onChange={(e) => setPaste({ ...paste, text: e.target.value })}
                      placeholder="A chapter, an article, a video transcript. Markdown headings split it into sections."
                    />
                  </label>
                  <div className="row">
                    <span className="hint grow">
                      {paste.text.trim()
                        ? `${paste.text.trim().split(/\s+/).length.toLocaleString()} words`
                        : ""}
                    </span>
                    <button
                      type="button"
                      className="soft-button"
                      disabled={!paste.text.trim() || s.busy}
                      onClick={() => void preview({ title: paste.title, text: paste.text })}
                    >
                      Continue
                    </button>
                  </div>
                </div>
              </>
            )}

            {s.outline && !s.job && (
              <div className="card">
                <div className="card-head">
                  <h3 className="grow">Source</h3>
                  <button
                    type="button"
                    className="quiet-button small"
                    onClick={() => patch({ outline: null })}
                  >
                    <X aria-hidden /> Choose another
                  </button>
                </div>
                <div className="grid-2">
                  <label className="field">
                    Title
                    <input value={s.title} onChange={(e) => patch({ title: e.target.value })} />
                  </label>
                  <label className="field">
                    Author
                    <input
                      value={s.author}
                      onChange={(e) => patch({ author: e.target.value })}
                      placeholder="Optional"
                    />
                  </label>
                  <label className="field">
                    Kind
                    <select value={s.kind} onChange={(e) => patch({ kind: e.target.value })}>
                      {KINDS.map((k) => (
                        <option key={k} value={k}>
                          {k[0].toUpperCase() + k.slice(1)}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
                <div className="row">
                  <span className="grow muted">
                    Sections to read: {s.picked.length} of {s.outline.sections.length},{" "}
                    {words.toLocaleString()} words
                  </span>
                  <button
                    type="button"
                    className="quiet-button small"
                    onClick={() => patch({ picked: s.outline!.sections.map((_, i) => i) })}
                  >
                    All
                  </button>
                  <button type="button" className="quiet-button small" onClick={() => patch({ picked: [] })}>
                    None
                  </button>
                </div>
                <div className="section-list">
                  {s.outline.sections.map((section, i) => (
                    <label key={i}>
                      <input
                        type="checkbox"
                        checked={s.picked.includes(i)}
                        onChange={(e) =>
                          patch({
                            picked: e.target.checked ? [...s.picked, i] : s.picked.filter((p) => p !== i),
                          })
                        }
                      />
                      <span className="grow ellipsis">{section.title}</span>
                      <span className="count">{section.words.toLocaleString()} words</span>
                    </label>
                  ))}
                </div>
                <label className="field">
                  What to look for (optional)
                  <textarea
                    rows={2}
                    value={s.guidance}
                    onChange={(e) => patch({ guidance: e.target.value })}
                    placeholder="For example: practical techniques I can apply to my own writing"
                  />
                </label>
                <div className="row">
                  <span className="hint grow">
                    The selected text is sent to the model set in Settings. Nothing is written until you
                    approve it.
                  </span>
                  <button
                    type="button"
                    className="primary-button"
                    disabled={!aiReady || s.picked.length === 0 || !s.title.trim()}
                    onClick={start}
                  >
                    <Sparkles aria-hidden /> Extract ideas
                  </button>
                </div>
              </div>
            )}

            {s.job && s.proposal && (
              <>
                <div className="card">
                  <div className="card-head">
                    {running ? (
                      <LoaderCircle className="spin" aria-hidden />
                    ) : (
                      <Check aria-hidden style={{ color: "var(--accent)" }} />
                    )}
                    <h3 className="grow ellipsis">
                      {running ? "Reading" : s.job.status === "cancelled" ? "Stopped" : "Ready to review"}:{" "}
                      {s.job.title}
                    </h3>
                    <span className="count">
                      {s.job.done} of {s.job.total} sections
                    </span>
                    {running && (
                      <button
                        type="button"
                        className="soft-button small"
                        onClick={() => void api.ingestCancel(s.job!.id)}
                      >
                        <Square aria-hidden /> Stop
                      </button>
                    )}
                  </div>
                  <div
                    className="progress"
                    role="progressbar"
                    aria-valuemin={0}
                    aria-valuemax={s.job.total}
                    aria-valuenow={s.job.done}
                  >
                    <div style={{ width: `${(s.job.done / Math.max(1, s.job.total)) * 100}%` }} />
                  </div>
                </div>

                {s.proposal.sections.map((section, si) => (
                  <div key={si} className="card">
                    <div className="card-head">
                      <h3 className="grow">{section.title}</h3>
                      <span className="count">
                        {section.ideas.filter((i) => i.accepted).length} of {section.ideas.length} ideas
                      </span>
                    </div>
                    {section.error && (
                      <div className="banner error" style={{ margin: 0 }} role="alert">
                        <TriangleAlert aria-hidden />
                        <span>This section could not be read: {section.error}</span>
                      </div>
                    )}
                    {section.summary && <p className="muted">{section.summary}</p>}
                    {section.ideas.map((idea, ii) => (
                      <div key={ii} className={`idea ${idea.accepted ? "" : "off"}`}>
                        <input
                          type="checkbox"
                          checked={idea.accepted}
                          aria-label={`Keep: ${idea.title}`}
                          onChange={(e) => editIdea(si, ii, { accepted: e.target.checked })}
                        />
                        <div className="stack" style={{ gap: 4 }}>
                          <input
                            className="idea-title"
                            aria-label="Idea title"
                            value={idea.title}
                            disabled={running}
                            onChange={(e) => editIdea(si, ii, { title: e.target.value })}
                          />
                          <textarea
                            className="idea-body"
                            aria-label="Idea text"
                            value={idea.body}
                            disabled={running}
                            onChange={(e) => editIdea(si, ii, { body: e.target.value })}
                          />
                          {idea.quote && <div className="idea-quote">{idea.quote}</div>}
                          <div className="idea-foot">
                            {idea.concepts.map((c) => (
                              <span key={c} className="chip">
                                <span
                                  className="dot"
                                  style={{ background: "var(--kind-concept)" }}
                                  aria-hidden
                                />
                                {c}
                              </span>
                            ))}
                            {idea.tags.map((tag) => (
                              <span key={tag} className="chip">
                                #{tag}
                              </span>
                            ))}
                            {idea.related.map((r) => (
                              <span key={r} className="chip" title="Existing note this idea will link to">
                                <span
                                  className="dot"
                                  style={{ background: "var(--kind-idea)" }}
                                  aria-hidden
                                />
                                {r}
                              </span>
                            ))}
                          </div>
                        </div>
                      </div>
                    ))}
                  </div>
                ))}

                <div className="sticky-foot glass">
                  <span className="grow muted">
                    {running
                      ? "You can review sections as they arrive."
                      : `${accepted} of ${total} ideas selected`}
                  </span>
                  <button type="button" className="quiet-button" onClick={() => void discard()}>
                    Discard
                  </button>
                  {!running && total > 0 && (
                    <button type="button" className="quiet-button" onClick={() => setAll(accepted < total)}>
                      {accepted < total ? "Select all" : "Select none"}
                    </button>
                  )}
                  <button
                    type="button"
                    className="primary-button"
                    disabled={
                      running || s.busy || (accepted === 0 && !s.proposal.sections.some((x) => x.summary))
                    }
                    onClick={apply}
                  >
                    {s.busy ? <LoaderCircle className="spin" aria-hidden /> : <Check aria-hidden />}
                    Add to vault
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
