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
  type ReviewPatch,
  subscribe,
} from "../../core/api";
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
    <div className="card">
      <div className="card-head">
        <Check aria-hidden className="review-saved-mark" />
        <p className="grow" role="status">
          {undone ? "Saved, then undone." : reportText(report)}
        </p>
      </div>
      {!undone && (
        <div className="idea-foot">
          {notes.map((path) => (
            <button key={path} type="button" className="chip" onClick={() => void open(path)}>
              {noteName(path)}
            </button>
          ))}
        </div>
      )}
      <div className="row wrap">
        {!undone && (
          <button type="button" className="primary-button small" onClick={() => void open(report.source)}>
            Open the source note
          </button>
        )}
        {request && request.history_ids.length > 0 && (
          <button
            type="button"
            className="quiet-button small"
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

  return (
    <div className="main single">
      <section className="panel glass review" aria-label="Review">
        <div className="page">
          <div className="page-inner">
            <div className="row">
              <button
                type="button"
                className="quiet-button small"
                onClick={() => void go({ at: "assistant" })}
              >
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
              <p className="muted row" role="status">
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
                  <div className="card">
                    <p role="status">Discarded. Nothing was added.</p>
                  </div>
                )}
                {waiting && (
                  <>
                    <details className="card" open={review.sections.length === 1}>
                      <summary>Summary of the source</summary>
                      {review.sections.map((section) => (
                        <div key={section.title}>
                          {review.sections.length > 1 && <h3>{section.title}</h3>}
                          <p className="muted">{section.summary}</p>
                        </div>
                      ))}
                    </details>
                    {review.sections
                      .filter((s) => s.error)
                      .map((section) => (
                        <div key={section.title} className="banner error" role="alert">
                          <TriangleAlert aria-hidden />
                          <span>
                            {section.title} could not be read: {section.error}
                          </span>
                        </div>
                      ))}
                    {review.notice && <p className="muted">{review.notice}</p>}
                    <datalist id="review-topics">
                      {tags
                        .filter((t) => t.tag !== "source")
                        .map((t) => (
                          <option key={t.tag} value={t.tag} />
                        ))}
                    </datalist>
                    {ideas.map((idea, at) => (
                      <Fragment key={idea.id}>
                        {at === 0 && high > 0 && <h3 className="section-label">High importance ({high})</h3>}
                        {at === high && (
                          <h3 className="section-label">Low importance ({ideas.length - high})</h3>
                        )}
                        <IdeaRow
                          idea={idea}
                          newTopic={idea.topic !== "" && !topics.has(idea.topic)}
                          onChange={change}
                        />
                      </Fragment>
                    ))}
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
                            <span>{question.text}</span>
                          </label>
                        ))}
                      </>
                    )}
                    <div className="sticky-foot glass">
                      <span className="grow muted" role="status">
                        {picked} of {review.ideas.length} ideas ticked
                      </span>
                      <button
                        type="button"
                        className="quiet-button"
                        disabled={busy}
                        onClick={() => void finish(() => api.reviewDiscard(review.id))}
                      >
                        Discard
                      </button>
                      <button type="button" className="quiet-button" disabled={busy} onClick={tickAll}>
                        Tick all
                      </button>
                      <button
                        type="button"
                        className="primary-button"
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
