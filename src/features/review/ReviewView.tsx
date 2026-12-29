// The review of an added source: its ideas by importance, what to keep, where each goes and what it
// links to. Changes are saved as they are made; nothing is written before Save.
import { ArrowLeft, Check, LoaderCircle, TriangleAlert } from "lucide-react";
import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  type AssistantRequest,
  errorMessage,
  events,
  type IdeaPatch,
  type Review,
  type ReviewIdea,
  type ReviewPatch,
  subscribe,
} from "../../core/api";
import { capitalised } from "../../core/kinds";
import { useStore } from "../../core/store";
import { UndoRequest } from "../assistant/Changes";
import { ownWords } from "../assistant/text";
import { IdeaRow } from "./IdeaRow";
import { countsText, noteName, ordered, pickedCount, reportText } from "./text";
import "./review.css";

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
  const [review, setReview] = useState<Review | null>(null);
  const [request, setRequest] = useState<AssistantRequest | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Changes go one after the other, and Save waits for the last.
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const { go, fail, refresh } = useStore.getState();

  const tags = useStore((s) => s.listing.tags);
  const topicNames = useMemo(() => tags.map((t) => t.tag).filter((t) => t !== "source"), [tags]);
  const topics = useMemo(() => new Set(tags.map((t) => t.tag.toLowerCase())), [tags]);

  const load = useCallback(async () => {
    if (id === null) return;
    try {
      const [found, asked] = await Promise.all([api.reviewGet(id), api.requestGet(id)]);
      setReview(found);
      setRequest(asked);
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    }
  }, [id]);

  useEffect(() => {
    void load();
    // An undo, here or in the history, changes what the saved card says.
    return subscribe(
      events.historyChanged(() => {
        if (id !== null) api.requestGet(id).then(setRequest).catch(fail);
      }),
    );
  }, [id, load, fail]);

  const send = useCallback(
    (patch: ReviewPatch) => {
      if (id === null) return;
      queue.current = queue.current
        .then(() => api.reviewUpdate(id, patch))
        .catch(async (e) => {
          fail(e);
          await load();
        });
    },
    [id, fail, load],
  );

  const change = useCallback(
    (patch: IdeaPatch) => {
      setReview((old) =>
        old ? { ...old, ideas: old.ideas.map((i) => (i.id === patch.id ? { ...i, ...patch } : i)) } : old,
      );
      send({ ideas: [patch] });
    },
    [send],
  );

  const finish = async (work: () => Promise<Review>) => {
    setBusy(true);
    try {
      await useStore.getState().flushAll();
      await queue.current;
      setReview(await work());
      await refresh();
      if (id !== null) setRequest(await api.requestGet(id));
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  const tickAll = () => {
    setReview((old) => (old ? { ...old, ideas: old.ideas.map((i) => ({ ...i, ticked: true })) } : old));
    send({ tick_all: true });
  };

  const keepQuestion = (question: number, ticked: boolean) => {
    setReview((old) =>
      old ? { ...old, questions: old.questions.map((q) => (q.id === question ? { ...q, ticked } : q)) } : old,
    );
    send({ questions: [{ id: question, ticked }] });
  };

  const asked = review?.questions.filter((q) => q.ticked).length ?? 0;
  const waiting = review?.status === "open" && review.request_state === "needs_review";
  const picked = review ? pickedCount(review.ideas) : 0;
  const ideas = review ? ordered(review.ideas) : [];
  const high = ideas.filter((i) => i.importance === "high").length;
  const many = (review?.sources.length ?? 0) > 1;
  const sourceTitle = (at: number) => review?.sources[at]?.title ?? "";
  const byId = new Map<number, ReviewIdea>(review?.ideas.map((i) => [i.id, i]));

  return (
    <div className="main single">
      <section className="panel glass review" aria-label="Review">
        <div className="page">
          <div className="page-inner">
            <div className="line">
              <button type="button" className="btn ghost small" onClick={() => void go({ at: "assistant" })}>
                <ArrowLeft aria-hidden /> Back to requests
              </button>
            </div>
            {error && (
              <div className="banner error" role="alert">
                <TriangleAlert aria-hidden />
                <span>{error}</span>
              </div>
            )}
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
                        <div key={`${section.source}:${section.title}`} className="banner error" role="alert">
                          <TriangleAlert aria-hidden />
                          <span>
                            {many && `${sourceTitle(section.source)}, `}
                            {section.title} could not be read: {section.error}
                          </span>
                        </div>
                      ))}
                    {review.notice && <p className="secondary">{review.notice}</p>}
                    {ideas.map((idea, at) => {
                      const other = idea.same_as === null ? undefined : byId.get(idea.same_as);
                      return (
                        <Fragment key={idea.id}>
                          {at === 0 && high > 0 && (
                            <h3 className="section-label">High importance ({high})</h3>
                          )}
                          {at === high && (
                            <h3 className="section-label">Low importance ({ideas.length - high})</h3>
                          )}
                          <IdeaRow
                            idea={idea}
                            newTopic={idea.topic !== "" && !topics.has(idea.topic)}
                            topics={topicNames}
                            onChange={change}
                            from={many ? sourceTitle(idea.source) : undefined}
                            repeats={other?.title}
                            repeatsFrom={other && sourceTitle(other.source)}
                          />
                        </Fragment>
                      );
                    })}
                    {review.questions.length > 0 && (
                      <>
                        <h3 className="section-label">Open questions ({review.questions.length})</h3>
                        {review.questions.map((question) => (
                          <label key={question.id} className="review-question">
                            <input
                              type="checkbox"
                              checked={question.ticked}
                              onChange={(e) => keepQuestion(question.id, e.target.checked)}
                            />
                            <span>
                              {question.text}
                              {many && <span className="secondary"> ({sourceTitle(question.source)})</span>}
                            </span>
                          </label>
                        ))}
                      </>
                    )}
                    <div className="sticky-foot glass">
                      <span className="grow secondary" role="status">
                        {picked} of {review.ideas.length} ideas ticked
                      </span>
                      <button
                        type="button"
                        className="btn ghost"
                        disabled={busy}
                        onClick={() => void finish(() => api.reviewDiscard(review.id))}
                      >
                        Discard
                      </button>
                      <button type="button" className="btn ghost" disabled={busy} onClick={tickAll}>
                        Tick all
                      </button>
                      <button
                        type="button"
                        className="btn primary"
                        disabled={busy || picked + asked === 0}
                        onClick={() => void finish(() => api.reviewApply(review.id))}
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
    </div>
  );
}
