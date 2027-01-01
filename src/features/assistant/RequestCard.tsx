// One request: what was asked, where it stands, and what came of it.
import {
  ArrowUp,
  Check,
  CircleAlert,
  CircleHelp,
  CircleStop,
  Clock,
  Eye,
  FilePlus2,
  Info,
  LoaderCircle,
} from "lucide-react";
import { type ReactNode, useRef, useState } from "react";
import { api, type AssistantRequest, type Exchange, type Question, type RequestState } from "../../core/api";
import { useStore } from "../../core/store";
import { titleOf } from "../../core/text";
import { MarkdownInput } from "../notes/editor";
import { Markdown } from "../../design/Markdown";
import { KindDot } from "../../design/ui";
import { when, who } from "../history/text";
import { fileName } from "../ingest/files";
import { UndoRequest } from "./Changes";
import { loadRequests, typeReply, useAssistant } from "./state";
import { canReply, changesText, ownWords, searchedText, stateText } from "./text";
import { toast } from "../../theme-kit/ui/toast";

/** Where links in an answer are read from. */
const FROM = "Questions/answer.md";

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
      await useStore.getState().flushAll();
      await api.requestAnswer(id, question.id, value);
    });
  return (
    <div className="assistant-question" role="group" aria-label="Question">
      <div className="assistant-question-text">
        <Markdown text={question.text} from="Questions/answer.md" embedded />
      </div>
      {question.kind === "approval" ? (
        <div className="line">
          <button type="button" className="btn primary" onClick={() => answer("yes")}>
            Yes
          </button>
          <button type="button" className="btn" onClick={() => answer("no")}>
            No
          </button>
        </div>
      ) : (
        <>
          {question.options.length > 0 && (
            <div className="row">
              {question.options.map((option) => (
                <button key={option} type="button" className="btn small" onClick={() => answer(option)}>
                  {option}
                </button>
              ))}
            </div>
          )}
          <form
            className="line"
            onSubmit={(e) => {
              e.preventDefault();
              if (text.trim()) answer(text);
            }}
          >
            <MarkdownInput
              className="input-box grow"
              label="Your answer"
              value={text}
              onChange={setText}
              onSubmit={answer}
            />
            <button type="submit" className="btn primary" disabled={!text.trim()}>
              Answer
            </button>
          </form>
        </>
      )}
    </div>
  );
}

const nameOf = (path: string) => path.replace(/^.*\//, "").replace(/\.md$/i, "");

/** An answer, what it rests on and what was searched for it. `turn` is its place in the conversation. */
function AnswerBlock(props: { id: number; turn: number; said: Exchange }) {
  const { id, turn, said } = props;
  const notes = useStore((s) => s.listing.notes);
  const saved = said.saved_as;
  const { open, refresh, fail } = useStore.getState();
  const used = said.notes_used.map((path) => {
    const note = notes.find((n) => n.path === path);
    const kind = note?.kind ?? "note";
    const newer = said.replaced[path];
    const name = titleOf(note?.name ?? nameOf(path), kind);
    return {
      path,
      name: newer ? `${name}, replaced by ${nameOf(newer)}` : name,
      kind,
      here: Boolean(note),
    };
  });

  const save = async () => {
    try {
      const path = await api.answerSave(id, turn);
      await Promise.all([refresh(), loadRequests()]);
      toast(`Saved in Questions as "${nameOf(path)}".`, "success");
    } catch (e) {
      fail(e);
    }
  };

  return (
    <>
      {said.notice && (
        <p className="line">
          <Info aria-hidden /> {said.notice}
        </p>
      )}
      <div className="reader">
        <Markdown text={said.answer ?? ""} from={FROM} embedded />
      </div>
      <div className="row">
        {used.map((note) => (
          <button
            key={note.path}
            type="button"
            className="chip"
            disabled={!note.here}
            onClick={() => void open(note.path)}
          >
            <KindDot kind={note.kind} /> {note.name}
          </button>
        ))}
        {used.length === 0 && !said.notice && <span className="hint">This answer names no note.</span>}
        <span className="grow" />
        {saved ? (
          <button type="button" className="btn ghost small" onClick={() => void open(saved)}>
            Open saved note
          </button>
        ) : (
          <button type="button" className="btn ghost small" onClick={() => void save()}>
            <FilePlus2 aria-hidden /> Save as note
          </button>
        )}
      </div>
      {said.searched && (
        <details>
          <summary className="secondary">What was searched</summary>
          {searchedText(said.searched).map((line) => (
            <p key={line} className="hint">
              {line}
            </p>
          ))}
        </details>
      )}
    </>
  );
}

function Reply(props: { id: number; ready: boolean }) {
  const { id, ready } = props;
  const text = useAssistant((s) => s.replies[id] ?? "");
  const sending = useRef(false);
  const send = async (value: string) => {
    if (!value.trim() || !ready || sending.current) return;
    sending.current = true;
    await act(async () => {
      await useStore.getState().flushAll();
      await api.requestFollowUp(id, value);
      typeReply(id, "");
    });
    sending.current = false;
  };
  return (
    <div className="line">
      <MarkdownInput
        className="input-box grow"
        label="Reply"
        placeholder="Ask more about this, or say what to do next"
        disabled={!ready}
        value={text}
        onChange={(value) => typeReply(id, value)}
        onSubmit={(value) => void send(value)}
      />
      <button
        type="button"
        className="btn ghost icon"
        aria-label="Send reply"
        title="Send reply (Enter)"
        disabled={!text.trim() || !ready}
        onClick={() => void send(text)}
      >
        <ArrowUp aria-hidden />
      </button>
    </div>
  );
}

const asked = (text: string) => (
  <div className="reader">
    <Markdown text={text} from="Questions/request.md" embedded />
  </div>
);

/** What was said, and through whom. */
function Asked(props: { said: Exchange }) {
  const { said } = props;
  if (said.origin === "user") return <div className="assistant-asked">{asked(said.text)}</div>;
  return (
    <>
      <p className="secondary">Through {who(said.origin)}</p>
      <div className="assistant-asked">{asked(ownWords(said))}</div>
      <details>
        <summary className="secondary">What {who(said.origin)} handed over</summary>
        <div className="assistant-handed">{asked(said.text)}</div>
      </details>
    </>
  );
}

export function RequestCard(props: { request: AssistantRequest; newest?: boolean; ready?: boolean }) {
  const { request, ready = true } = props;
  // An earlier request that is over shows what was asked first and how it went; the rest on demand.
  const [opened, setOpened] = useState(false);
  const earlier = props.newest === false && (request.state === "done" || request.state === "cancelled");
  const details = !earlier || opened;
  const { id, state, turns } = request;
  const written = useAssistant((s) => (state === "running" ? s.writing[id] : undefined));
  const first = turns[0] ?? request;
  const over = state === "done" || state === "cancelled";
  const stoppable = state === "waiting" || state === "running" || state === "needs_answer";
  const retry = state === "failed" || state === "cancelled";

  return (
    <article className={`card assistant-request ${state}`} aria-label={first.text}>
      {details ? (
        <>
          {turns.map((said, turn) => (
            <div key={turn} className="assistant-turn">
              <Asked said={said} />
              {said.answer ? <AnswerBlock id={id} turn={turn} said={said} /> : <p>{said.summary}</p>}
            </div>
          ))}
          <Asked said={request} />
        </>
      ) : (
        <Asked said={first} />
      )}
      {request.files.length > 0 && (
        <div className="row">
          {request.files.map((path) => (
            <span key={path} className="badge" title={path}>
              <KindDot kind="source" /> {fileName(path).replace(/\.(md|txt|page)$/i, "")}
            </span>
          ))}
        </div>
      )}
      <div className="row assistant-state">
        <span className="line" role="status">
          {ICONS[state]} {stateText(request, Boolean(written))}
        </span>
        <span className="count">{when(request.created)}</span>
        <span className="grow" />
        {state === "needs_review" && (
          <button
            type="button"
            className="btn primary small"
            onClick={() => void useStore.getState().openReview(id)}
          >
            Review
          </button>
        )}
        {stoppable && (
          <button
            type="button"
            className="btn ghost small"
            onClick={() => void act(() => api.requestCancel(id))}
          >
            <CircleStop aria-hidden /> Stop
          </button>
        )}
        {retry && (
          <button type="button" className="btn small" onClick={() => void act(() => api.requestRetry(id))}>
            Try again
          </button>
        )}
        {earlier && (
          <button
            type="button"
            className="btn ghost small"
            aria-expanded={opened}
            onClick={() => setOpened(!opened)}
          >
            {opened ? "Hide details" : "Details"}
          </button>
        )}
      </div>
      {state === "failed" && request.error && (
        <p className="error-text" role="alert">
          {request.error.message}
        </p>
      )}
      {request.question && <QuestionForm key={request.question.id} id={id} question={request.question} />}
      {written && (
        <div className="reader">
          <Markdown text={written} from={FROM} embedded />
        </div>
      )}
      {details && over && request.answer && <AnswerBlock id={id} turn={turns.length} said={request} />}
      {details && state === "done" && !request.answer && <p>{request.summary}</p>}
      {details && (state === "needs_review" || (state === "cancelled" && request.review_ref)) && (
        <p className="secondary">{request.summary}</p>
      )}
      {details && request.changes > 0 && (
        <div className="row">
          <span className="secondary">{changesText(request)}</span>
          <span className="grow" />
          <button
            type="button"
            className="btn ghost small"
            onClick={() => void useStore.getState().showChanges(request.history_ids)}
          >
            Show changes
          </button>
          {request.undone < request.changes && state !== "running" && (
            <UndoRequest request={request} onDone={() => void loadRequests()} />
          )}
        </div>
      )}
      {details && canReply(request) && <Reply id={id} ready={ready} />}
    </article>
  );
}
