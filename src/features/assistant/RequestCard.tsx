// One request: what was asked, where it stands, and what came of it.
import {
  Check,
  CircleAlert,
  CircleHelp,
  CircleStop,
  Clock,
  Eye,
  FilePlus2,
  LoaderCircle,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import { api, type AssistantRequest, type Question, type RequestState } from "../../core/api";
import { useStore } from "../../core/store";
import { Markdown } from "../../design/Markdown";
import { KindDot } from "../../design/ui";
import { when } from "../history/text";
import { fileName } from "../ingest/files";
import { UndoRequest } from "./Changes";
import { loadRequests, useAssistant } from "./state";
import { answerNote, changesText, isAnswer, ownWords, stateText } from "./text";

const ICONS: Record<RequestState, ReactNode> = {
  waiting: <Clock aria-hidden />,
  running: <LoaderCircle className="spin" aria-hidden />,
  needs_answer: <CircleHelp aria-hidden />,
  needs_review: <Eye aria-hidden />,
  done: <Check aria-hidden />,
  failed: <CircleAlert aria-hidden />,
  cancelled: <CircleStop aria-hidden />,
};

/** Runs a command on a request and shows the list as it is afterwards. */
async function act(work: () => Promise<unknown>): Promise<void> {
  try {
    await work();
  } catch (e) {
    useStore.getState().fail(e);
  }
  await loadRequests();
}

function QuestionForm(props: { id: number; question: Question }) {
  const { id, question } = props;
  const [text, setText] = useState("");
  const answer = (value: string) =>
    void act(async () => {
      await useStore.getState().flush?.();
      await api.requestAnswer(id, question.id, value);
    });
  return (
    <div className="assistant-question" role="group" aria-label="Question">
      <p>{question.text}</p>
      {question.kind === "approval" ? (
        <div className="row">
          <button type="button" className="primary-button" onClick={() => answer("yes")}>
            Yes
          </button>
          <button type="button" className="soft-button" onClick={() => answer("no")}>
            No
          </button>
        </div>
      ) : (
        <>
          {question.options.length > 0 && (
            <div className="row wrap">
              {question.options.map((option) => (
                <button
                  key={option}
                  type="button"
                  className="soft-button small"
                  onClick={() => answer(option)}
                >
                  {option}
                </button>
              ))}
            </div>
          )}
          <form
            className="row"
            onSubmit={(e) => {
              e.preventDefault();
              if (text.trim()) answer(text);
            }}
          >
            <input
              className="input grow"
              aria-label="Your answer"
              value={text}
              onChange={(e) => setText(e.target.value)}
            />
            <button type="submit" className="primary-button" disabled={!text.trim()}>
              Answer
            </button>
          </form>
        </>
      )}
    </div>
  );
}

function AnswerBlock(props: { request: AssistantRequest }) {
  const { request } = props;
  const notes = useStore((s) => s.listing.notes);
  const saved = useAssistant((s) => s.saved[request.id]);
  const { open, refresh, toast, fail } = useStore.getState();
  const used = request.notes_used.map((path) => {
    const note = notes.find((n) => n.path === path);
    const name = note?.name ?? path.replace(/^.*\//, "").replace(/\.md$/i, "");
    return { path, name, kind: note?.kind ?? "note", here: Boolean(note) };
  });

  const save = async () => {
    try {
      const content = answerNote(
        request.user_words,
        request.answer ?? "",
        used.map((n) => n.name),
      );
      const path = await api.create("Inbox", request.user_words.slice(0, 80), { content });
      await refresh();
      useAssistant.setState((s) => ({ saved: { ...s.saved, [request.id]: path } }));
      toast("Saved the answer to Inbox.", "ok");
    } catch (e) {
      fail(e);
    }
  };

  return (
    <>
      <div className="reader">
        <Markdown text={request.answer ?? ""} from="Inbox/answer.md" />
      </div>
      <div className="row wrap">
        {used.map((note) => (
          <button
            key={note.path}
            type="button"
            className="chip"
            disabled={!note.here}
            onClick={() => open(note.path)}
          >
            <KindDot kind={note.kind} /> {note.name}
          </button>
        ))}
        {used.length === 0 && <span className="hint">No note was used for this answer.</span>}
        <span className="grow" />
        {saved ? (
          <button type="button" className="quiet-button small" onClick={() => open(saved)}>
            Open saved note
          </button>
        ) : (
          <button type="button" className="quiet-button small" onClick={() => void save()}>
            <FilePlus2 aria-hidden /> Save as note
          </button>
        )}
      </div>
    </>
  );
}

export function RequestCard(props: { request: AssistantRequest }) {
  const { request } = props;
  const { id, state } = request;
  const answered = isAnswer(request);
  const stoppable = state === "waiting" || state === "running" || state === "needs_answer";
  const retry = state === "failed" || state === "cancelled";

  return (
    <article className={`card assistant-request ${state}`} aria-label={request.text}>
      {request.origin === "franziska" ? (
        <>
          <p className="muted">Through Franziska</p>
          <p className="assistant-asked">{ownWords(request)}</p>
          <details>
            <summary className="muted">What Franziska handed over</summary>
            <p className="assistant-handed">{request.text}</p>
          </details>
        </>
      ) : (
        <p className="assistant-asked">{request.text}</p>
      )}
      {request.files.length > 0 && (
        <div className="row wrap">
          {request.files.map((path) => (
            <span key={path} className="chip" title={path}>
              {fileName(path)}
            </span>
          ))}
        </div>
      )}
      <div className="row wrap assistant-state">
        <span className="row" role="status">
          {ICONS[state]} {stateText(request)}
        </span>
        <span className="count">{when(request.created)}</span>
        <span className="grow" />
        {state === "needs_review" && (
          <button
            type="button"
            className="primary-button small"
            onClick={() => useStore.getState().openReview(id)}
          >
            Review
          </button>
        )}
        {stoppable && (
          <button
            type="button"
            className="quiet-button small"
            onClick={() => void act(() => api.requestCancel(id))}
          >
            <CircleStop aria-hidden /> Stop
          </button>
        )}
        {retry && (
          <button
            type="button"
            className="soft-button small"
            onClick={() => void act(() => api.requestRetry(id))}
          >
            Try again
          </button>
        )}
      </div>
      {state === "failed" && request.error && (
        <p className="error-text" role="alert">
          {request.error.message}
        </p>
      )}
      {request.question && <QuestionForm key={request.question.id} id={id} question={request.question} />}
      {answered && <AnswerBlock request={request} />}
      {state === "done" && !answered && <p>{request.summary}</p>}
      {(state === "needs_review" || (state === "cancelled" && request.review_ref)) && (
        <p className="muted">{request.summary}</p>
      )}
      {request.changes > 0 && (
        <div className="row wrap">
          <span className="muted">{changesText(request)}</span>
          <span className="grow" />
          <button
            type="button"
            className="quiet-button small"
            onClick={() => useStore.getState().showChanges(request.history_ids)}
          >
            Show changes
          </button>
          {request.undone < request.changes && state !== "running" && (
            <UndoRequest request={request} onDone={() => void loadRequests()} />
          )}
        </div>
      )}
    </article>
  );
}
