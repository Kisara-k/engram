// The instruction box: say what you want done or ask a question, and follow the requests below,
// newest first.
import { ArrowUp, MessagesSquare } from "lucide-react";
import { useEffect, useRef } from "react";
import { api, events, subscribe } from "../../core/api";
import { useStore } from "../../core/store";
import { Empty } from "../../design/ui";
import { ASSISTANT, openModels, useTaskProblem } from "../models/state";
import { AttachButtons, AttachedFiles } from "./Attach";
import { RequestCard } from "./RequestCard";
import { loadRequests, showOlder, useAssistant } from "./state";

const STARTERS = [
  "What are the main ideas in my notes about learning?",
  "Which notes disagree with each other?",
  "Summarise what I know about attention.",
];

export function AssistantView() {
  const draft = useAssistant((s) => s.draft);
  const requests = useAssistant((s) => s.requests);
  const limit = useAssistant((s) => s.limit);
  const vault = useStore((s) => s.info?.vault?.root);
  const problem = useTaskProblem(ASSISTANT);
  const ready = problem === null;
  const sending = useRef(false);

  useEffect(() => {
    useAssistant.setState({ requests: null });
    void loadRequests();
    const reload = () => void loadRequests();
    const stops = [subscribe(events.requestsChanged(reload)), subscribe(events.historyChanged(reload))];
    return () => stops.forEach((stop) => stop());
  }, [vault]);

  const send = async (text: string) => {
    if (!text.trim() || !ready || sending.current) return;
    sending.current = true;
    const { flush, fail } = useStore.getState();
    try {
      // The Assistant reads the files, so typed text has to be in them.
      await flush?.();
      const { files } = useAssistant.getState();
      await api.requestSubmit(text, files);
      useAssistant.setState((s) => (s.draft === text ? { draft: "", files: [] } : {}));
    } catch (e) {
      fail(e);
    }
    sending.current = false;
    await loadRequests();
  };

  return (
    <div className="main single">
      <section className="panel glass assistant" aria-label="Assistant">
        <div className="assistant-head">
          <div className="assistant-inner">
            <div className="ask-box glass">
              <AttachButtons />
              <textarea
                rows={2}
                autoFocus
                value={draft}
                aria-label="Instruction or question"
                placeholder={problem ?? "Tell Engram what to do, or ask your notes"}
                disabled={!ready}
                onChange={(e) => useAssistant.setState({ draft: e.target.value })}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                    e.preventDefault();
                    void send(draft);
                  }
                }}
              />
              <button
                type="button"
                className="icon-button"
                aria-label="Send"
                title="Send (Enter)"
                disabled={!draft.trim() || !ready}
                onClick={() => void send(draft)}
              >
                <ArrowUp aria-hidden />
              </button>
            </div>
            <AttachedFiles />
            {problem ? (
              <div className="row wrap">
                <span role="status">{problem}</span>
                <button type="button" className="soft-button small" onClick={openModels}>
                  Open Settings on Models
                </button>
              </div>
            ) : (
              <p className="hint">Enter sends, Shift+Enter starts a new line. Every change can be undone.</p>
            )}
          </div>
        </div>
        <div className="assistant-scroll">
          <div className="assistant-inner">
            {requests?.length === 0 && (
              <Empty icon={<MessagesSquare aria-hidden />} title="No requests yet">
                <p>Answers name the notes they used. What gets done is listed here with an Undo.</p>
                {ready && (
                  <div className="row wrap" style={{ justifyContent: "center", marginTop: 6 }}>
                    {STARTERS.map((q) => (
                      <button key={q} type="button" className="chip" onClick={() => void send(q)}>
                        {q}
                      </button>
                    ))}
                  </div>
                )}
              </Empty>
            )}
            {requests?.map((request) => (
              <RequestCard key={request.id} request={request} />
            ))}
            {requests && requests.length >= limit && (
              <button type="button" className="quiet-button" onClick={showOlder}>
                Show older
              </button>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
