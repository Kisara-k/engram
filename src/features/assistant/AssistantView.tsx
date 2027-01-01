// The instruction box: say what you want done or ask a question, and follow the requests below,
// newest first.
import { ArrowUp } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, events, subscribe } from "../../core/api";
import { useStore } from "../../core/store";
import "./assistant.css";
import { ASSISTANT, openModels, useTaskProblem } from "../models/state";
import { MarkdownInput } from "../notes/editor";
import { AttachButtons, AttachedFiles } from "./Attach";
import { RequestCard } from "./RequestCard";
import { loadRequests, showOlder, showWriting, useAssistant } from "./state";
import { Notice } from "../../theme-kit/ui/Notice";

export function AssistantView() {
  const draft = useAssistant((s) => s.draft);
  const requests = useAssistant((s) => s.requests);
  const limit = useAssistant((s) => s.limit);
  const root = useStore((s) => s.info?.brain?.root);
  const problem = useTaskProblem(ASSISTANT);
  const ready = problem === null;
  const sending = useRef(false);
  const empty = requests?.length === 0;
  const [starters, setStarters] = useState<string[]>([]);

  const handed = useStore((s) => s.handed);
  useEffect(() => {
    if (handed === null) return;
    useAssistant.setState({ draft: handed });
    useStore.getState().set({ handed: null });
  }, [handed]);

  useEffect(() => {
    useAssistant.setState({ requests: null });
    void loadRequests();
    const reload = () => void loadRequests();
    const stops = [
      subscribe(events.requestsChanged(reload)),
      subscribe(events.historyChanged(reload)),
      subscribe(events.requestWriting(showWriting)),
    ];
    return () => stops.forEach((stop) => stop());
  }, [root]);

  useEffect(() => {
    if (!empty) return;
    let live = true;
    // Only a help to begin with: without them the box above is all there is.
    api.assistantStarters().then(
      (found) => live && setStarters(found),
      () => live && setStarters([]),
    );
    return () => {
      live = false;
    };
  }, [empty, root]);

  const send = async (text: string) => {
    if (!text.trim() || !ready || sending.current) return;
    sending.current = true;
    const { flushAll, fail } = useStore.getState();
    try {
      // The Assistant reads the files, so typed text has to be in them.
      await flushAll();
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
      <section className="panel card flush assistant" aria-label="Assistant">
        <div className="assistant-head">
          <div className="assistant-inner">
            <div className="ask-box card flush">
              <AttachButtons />
              <MarkdownInput
                className="ask-input"
                label="Instruction or question"
                placeholder={problem ?? "Tell Engram what to do, or ask a question"}
                autoFocus
                disabled={!ready}
                value={draft}
                onChange={(value) => useAssistant.setState({ draft: value })}
                onSubmit={(value) => void send(value)}
              />
              <button
                type="button"
                className="btn ghost icon"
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
            ) : (
              <p className="hint">Enter sends, Shift+Enter starts a new line. Every change can be undone.</p>
            )}
          </div>
        </div>
        <div className="assistant-scroll">
          <div className="assistant-inner">
            {empty && (
              <div className="state">
                <p className="secondary">
                  No requests yet. Answers name the notes they used, and what gets done is listed here with an
                  Undo.
                </p>
                {ready && starters.length > 0 && (
                  <div className="row">
                    {starters.map((q) => (
                      <button key={q} type="button" className="chip" onClick={() => void send(q)}>
                        {q}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            )}
            {requests?.map((request, at) => (
              <RequestCard key={request.id} request={request} newest={at === 0} ready={ready} />
            ))}
            {requests && requests.length >= limit && (
              <button type="button" className="btn ghost" onClick={showOlder}>
                Show older
              </button>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
