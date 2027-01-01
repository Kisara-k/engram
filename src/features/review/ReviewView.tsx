// The review of an added source: its ideas by importance, what to keep, where each goes and what it
// links to. Changes are saved as they are made; nothing is written before Save.
import { ArrowLeft, Check, LoaderCircle, TriangleAlert } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  type AssistantRequest,
  errorMessage,
  events,
  type IdeaPatch,
  type Review,
  type ReviewIdea,
  subscribe,
} from "../../core/api";
import { capitalised } from "../../core/kinds";
import { useStore } from "../../core/store";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { UndoRequest } from "../assistant/Changes";
import { ownWords } from "../assistant/text";
import { useReviewChanges } from "./changes";
import { IdeaRow } from "./IdeaRow";
import { PassagePanel } from "./PassagePanel";
import {
  type Arrangement,
  arranged,
  countsText,
  needsLook,
  noteName,
  opensTopic,
  pickedCount,
  reportText,
} from "./text";
import { focusIdea, useReviewKeys } from "./useReviewKeys";
import { Notice } from "../../theme-kit/ui/Notice";
import "./review.css";
import { toast } from "../../theme-kit/ui/toast";
import { undoWith } from "../history/undo";

function Saved(props: { review: Review; request: AssistantRequest | null; reload: () => void }) {
  const { review, request } = props;
  const report = review.report!;
  const { open, showChanges } = useStore.getState();
  const undone = request !== null && request.changes > 0 && request.undone >= request.changes;
  const notes = [...report.new_notes, ...report.added_to];
  return (
    <div className="card inset">
      <div className="card-head">
        <Check aria-hidden className="review-saved-mark" />
        <p className="grow" role="status">
          {undone ? "Saved, then undone." : reportText(report)}
        </p>
      </div>
      {!undone && report.sources.length > 1 && (
        <div className="idea-foot" role="group" aria-label="Source notes">
          <span className="review-label">Source notes</span>
          {report.sources.map((path) => (
            <button key={path} type="button" className="chip" onClick={() => void open(path)}>
              {noteName(path)}
            </button>
          ))}
        </div>
      )}
      {!undone && (
        <div className="idea-foot">
          {notes.map((path) => (
            <button key={path} type="button" className="chip" onClick={() => void open(path)}>
              {noteName(path)}
            </button>
          ))}
        </div>
      )}
      <div className="row">
        {!undone && report.sources.length <= 1 && (
          <button type="button" className="btn primary small" onClick={() => void open(report.source)}>
            Open the source note
          </button>
        )}
        {request && request.history_ids.length > 0 && (
          <button
            type="button"
            className="btn ghost small"
            onClick={() => void showChanges(request.history_ids)}
          >
            Show changes
          </button>
        )}
        <span className="grow" />
        {request && !undone && <UndoRequest request={request} onDone={props.reload} />}
      </div>
    </div>
  );
}

export function ReviewView() {
  const id = useStore((s) => (s.place.at === "review" ? s.place.id : null));
  const [request, setRequest] = useState<AssistantRequest | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [opened, setOpened] = useState<ReadonlySet<number>>(new Set());
  const [passage, setPassage] = useState<number | null>(null);
  const [chosen, setChosen] = useState<Arrangement | null>(null);
  // The ideas as they were when last put in order. They keep their places while they are changed,
  // so that nothing moves away from under the owner's hands.
  const [placed, setPlaced] = useState<ReviewIdea[]>([]);
  const page = useRef<HTMLElement>(null);
  const loader = useRef<() => Promise<void>>(async () => {});
  const reload = useCallback(() => loader.current(), []);
  const { review, now, take, change, undo, undoable, settled } = useReviewChanges(id, reload);
  const { go, fail, refresh } = useStore.getState();

  const tags = useStore((s) => s.listing.tags);
  const topicNames = useMemo(() => tags.map((t) => t.tag).filter((t) => t !== "source"), [tags]);
  const topics = useMemo(() => new Set(tags.map((t) => t.tag.toLowerCase())), [tags]);

  const load = useCallback(async () => {
    if (id === null) return;
    try {
      const [found, asked] = await Promise.all([api.reviewGet(id), api.requestGet(id)]);
      take(found);
      setPlaced(found.ideas);
      setRequest(asked);
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    }
  }, [id, take]);

  useEffect(() => {
    loader.current = load;
    void load();
    // An undo, here or in the history, changes what the saved card says.
    return subscribe(
      events.historyChanged(() => {
        if (id !== null) api.requestGet(id).then(setRequest).catch(fail);
      }),
    );
  }, [id, load, fail]);

  const changeIdea = useCallback((patch: IdeaPatch) => change({ ideas: [patch] }), [change]);

  const openIdea = useCallback((idea: number, open: boolean) => {
    setOpened((old) => {
      const next = new Set(old);
      if (open) next.add(idea);
      else next.delete(idea);
      return next;
    });
  }, []);

  const finish = async (work: () => Promise<Review>) => {
    setBusy(true);
    try {
      await useStore.getState().flushAll();
      await settled();
      take(await work());
      await refresh();
      if (id !== null) setRequest(await api.requestGet(id));
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  const discard = (review: number) =>
    finish(async () => {
      const gone = await api.reviewDiscard(review);
      toast("Ideas discarded", "success", {
        undo: undoWith(async () => {
          await api.reviewReopen(review);
          await loader.current();
        }),
      });
      return gone;
    });

  const tick = (which: (idea: ReviewIdea) => boolean) => {
    const ideas = (now.current?.ideas ?? []).filter((i) => !i.ticked && which(i));
    if (ideas.length > 0) change({ ideas: ideas.map((i) => ({ id: i.id, ticked: true })) });
  };

  const takeBack = () => {
    const idea = undo();
    if (idea !== null) focusIdea(page.current, idea);
  };

  const asked = review?.questions.filter((q) => q.ticked).length ?? 0;
  const waiting = review?.status === "open" && review.request_state === "needs_review";
  const picked = review ? pickedCount(review.ideas) : 0;
  const canSave = waiting && !busy && picked + asked > 0;
  const save = () => {
    if (review && canSave) void finish(() => api.reviewApply(review.id));
  };
  const look = useMemo(() => placed.filter((i) => needsLook(i)).length, [placed]);
  const by = chosen ?? (look > 0 && look < placed.length ? "look" : "importance");
  const groups = useMemo(() => arranged(placed, by), [placed, by]);
  const many = (review?.sources.length ?? 0) > 1;
  const sourceTitle = (at: number) => review?.sources[at]?.title ?? "";
  const byId = new Map<number, ReviewIdea>(review?.ideas.map((i) => [i.id, i]));

  const ideaOf = (idea: number) => now.current?.ideas.find((i) => i.id === idea);
  useReviewKeys(page, waiting && !busy, {
    tick: (idea) => changeIdea({ id: idea, ticked: !ideaOf(idea)?.ticked }),
    importance: (idea, importance) => {
      if (ideaOf(idea)?.importance !== importance) changeIdea({ id: idea, importance });
    },
    edit: (idea) => openIdea(idea, !opened.has(idea)),
    passage: setPassage,
    save,
    undo: takeBack,
  });

  return (
    <div className="main single">
      <section ref={page} className="panel card flush review" aria-label="Review">
        <div className="page">
          <div className="page-inner">
            <div className="line">
              <button type="button" className="btn ghost small" onClick={() => void go({ at: "assistant" })}>
                <ArrowLeft aria-hidden /> Back to requests
              </button>
            </div>
            {error && <Notice kind="danger">{error}</Notice>}
            {!review && !error && (
              <p className="secondary line" role="status">
                <LoaderCircle className="spin" aria-hidden /> Opening the review
              </p>
            )}
            {review && (
              <>
                <div className="page-head">
                  <h2>Review: {review.title}</h2>
                  <p>
                    {countsText(review)}. Instruction: {request ? ownWords(request) : review.instruction}
                  </p>
                </div>
                {review.status === "applied" && review.report && (
                  <Saved review={review} request={request} reload={() => void load()} />
                )}
                {review.status === "discarded" && (
                  <div className="card inset">
                    <p role="status">Discarded. Nothing was added.</p>
                  </div>
                )}
                {waiting && (
                  <>
                    <details className="card inset" open={review.sections.length === 1}>
                      <summary>{many ? "Summaries of the sources" : "Summary of the source"}</summary>
                      {many ? (
                        review.sources.map((source, at) => {
                          const sections = review.sections.filter((s) => s.source === at);
                          return (
                            <div key={at}>
                              <h3>{source.title}</h3>
                              <p className="hint">
                                {[capitalised(source.kind), source.author].filter(Boolean).join(", ")}
                              </p>
                              {sections.map((section, i) => (
                                <div key={i}>
                                  {sections.length > 1 && <h4>{section.title}</h4>}
                                  <p className="secondary">{section.summary}</p>
                                </div>
                              ))}
                            </div>
                          );
                        })
                      ) : (
                        <>
                          {review.sections.map((section) => (
                            <div key={section.title}>
                              {review.sections.length > 1 && <h3>{section.title}</h3>}
                              <p className="secondary">{section.summary}</p>
                            </div>
                          ))}
                        </>
                      )}
                    </details>
                    {review.sections
                      .filter((s) => s.error)
                      .map((section) => (
                        <div
                          key={`${section.source}:${section.title}`}
                          className="notice danger"
                          role="alert"
                        >
                          <TriangleAlert aria-hidden />
                          <p>
                            {many && `${sourceTitle(section.source)}, `}
                            {section.title} could not be read: {section.error}
                          </p>
                        </div>
                      ))}
                    {review.notice && <p className="secondary">{review.notice}</p>}
                    <div className="review-tools">
                      {look > 0 && (
                        <ToggleBar
                          aria-label="Order of the ideas"
                          value={by}
                          onChange={(next) => {
                            setChosen(next);
                            setPlaced(review.ideas);
                          }}
                          options={[
                            { value: "look", label: `Needs a look (${look})` },
                            { value: "importance", label: "By importance" },
                          ]}
                        />
                      )}
                      <p className="hint">
                        J and K move, Space ticks, H and L set the importance, E edits, Enter shows the
                        passage, Esc leaves a field, Ctrl+Z takes back, Ctrl+Enter saves.
                      </p>
                    </div>
                    {groups.map((group) => (
                      <section key={group.title} className="review-group" aria-label={group.title}>
                        <h3 className="section-label">
                          {group.title} ({group.ids.length})
                        </h3>
                        {group.ids.map((at) => {
                          const idea = byId.get(at);
                          if (!idea) return null;
                          const other = idea.same_as === null ? undefined : byId.get(idea.same_as);
                          return (
                            <IdeaRow
                              key={at}
                              review={review.id}
                              idea={idea}
                              newTopic={opensTopic(idea, topics)}
                              topics={topicNames}
                              opened={opened.has(at)}
                              onOpen={openIdea}
                              onPassage={setPassage}
                              onChange={changeIdea}
                              settled={settled}
                              from={many ? sourceTitle(idea.source) : undefined}
                              repeats={other?.title}
                              repeatsFrom={other && sourceTitle(other.source)}
                            />
                          );
                        })}
                      </section>
                    ))}
                    {review.questions.length > 0 && (
                      <>
                        <h3 className="section-label">Open questions ({review.questions.length})</h3>
                        {review.questions.map((question) => (
                          <label key={question.id} className="with-mark">
                            <input
                              type="checkbox"
                              checked={question.ticked}
                              onChange={(e) =>
                                change({ questions: [{ id: question.id, ticked: e.target.checked }] })
                              }
                            />
                            <span>
                              {question.text}
                              {many && <span className="secondary"> ({sourceTitle(question.source)})</span>}
                            </span>
                          </label>
                        ))}
                      </>
                    )}
                    <div className="sticky-foot card flush glass">
                      <span className="grow secondary" role="status">
                        {picked} of {review.ideas.length} ideas ticked
                      </span>
                      <button
                        type="button"
                        className="btn ghost"
                        disabled={busy || !undoable}
                        title="Take back the last change (Ctrl+Z)"
                        onClick={takeBack}
                      >
                        Undo
                      </button>
                      <button
                        type="button"
                        className="btn ghost"
                        disabled={busy}
                        onClick={() => void discard(review.id)}
                      >
                        Discard
                      </button>
                      <button
                        type="button"
                        className="btn ghost"
                        disabled={busy}
                        onClick={() => tick((i) => i.importance === "high")}
                      >
                        Tick all high
                      </button>
                      <button
                        type="button"
                        className="btn ghost"
                        disabled={busy}
                        onClick={() => tick(() => true)}
                      >
                        Tick all
                      </button>
                      <button
                        type="button"
                        className="btn primary"
                        disabled={!canSave}
                        title="Save what is ticked (Ctrl+Enter)"
                        onClick={save}
                      >
                        {busy ? <LoaderCircle className="spin" aria-hidden /> : <Check aria-hidden />}
                        Save selected ({picked + asked})
                      </button>
                    </div>
                  </>
                )}
              </>
            )}
          </div>
        </div>
      </section>
      {waiting && passage !== null && (
        <PassagePanel key={passage} review={review.id} idea={passage} onClose={() => setPassage(null)} />
      )}
    </div>
  );
}
