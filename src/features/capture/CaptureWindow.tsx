// The capture window: a thought for today's journal or a source, taken without leaving the program
// one is in. The window is hidden, not closed, so what is typed stays until it is saved.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ClipboardPaste, LoaderCircle, X } from "lucide-react";
import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage, events, subscribe } from "../../core/api";
import { Chip, IconButton } from "../../design/ui";
import { asAddress } from "../ingest/draft";
import { fileName } from "../ingest/files";
import { saveSource } from "./save";
import "./capture.css";

const KEY = "engram.capture";
/** How long the confirmation stays before the window goes. */
const CONFIRMED = 1200;

type Note = { tone: "ok" | "busy" | "error"; text: string } | null;

const hide = () => void api.captureHide().catch(() => {});

export function CaptureWindow() {
  const [text, setText] = useState(() => localStorage.getItem(KEY) ?? "");
  const [files, setFiles] = useState<string[]>([]);
  const [offer, setOffer] = useState<string | null>(null);
  const [note, setNote] = useState<Note>(null);
  const [over, setOver] = useState(false);
  const input = useRef<HTMLTextAreaElement>(null);
  const going = useRef<number | undefined>(undefined);
  const busy = note?.tone === "busy";

  useEffect(() => localStorage.setItem(KEY, text), [text]);

  useEffect(() => {
    const shown = () => {
      window.clearTimeout(going.current);
      input.current?.focus();
      setNote((n) => (n?.tone === "ok" ? null : n));
      api.clipboardOffer().then(setOffer, () => setOffer(null));
    };
    // The first time, the window may be shown before this page listens.
    shown();
    const stops = [
      subscribe(events.captureShown(shown)),
      subscribe(
        getCurrentWebview().onDragDropEvent(({ payload }) => {
          setOver(payload.type === "enter" || payload.type === "over");
          if (payload.type === "drop") {
            window.clearTimeout(going.current);
            setNote(null);
            setFiles((have) => [...new Set([...have, ...payload.paths])]);
          }
        }),
      ),
    ];
    return () => stops.forEach((stop) => stop());
  }, []);

  const type = (next: string) => {
    window.clearTimeout(going.current);
    setText(next);
    setNote(null);
  };

  const save = useCallback(async (doing: string, work: () => Promise<string>) => {
    setNote({ tone: "busy", text: doing });
    try {
      const done = await work();
      setText("");
      setFiles([]);
      setOffer(null);
      setNote({ tone: "ok", text: done });
      going.current = window.setTimeout(hide, CONFIRMED);
    } catch (e) {
      setNote({ tone: "error", text: errorMessage(e) });
    }
    input.current?.focus();
  }, []);

  const toJournal = () => {
    if (busy) return;
    if (files.length > 0)
      return setNote({ tone: "error", text: "Files can only be added as a source. Press Ctrl+Enter." });
    if (text.trim())
      void save("Saving", async () => {
        await api.journalAdd(text);
        return "Added to today's journal.";
      });
  };
  const toSource = () => {
    if (busy || (!text.trim() && files.length === 0)) return;
    void save(asAddress(text) ? "Opening the page" : "Reading it", async () => {
      const count = await saveSource(text, files);
      return count === 1 ? "Added as a source." : `Added ${count} sources.`;
    });
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "Escape") hide();
    else if (e.key === "Enter" && !e.shiftKey && !e.altKey && e.target === input.current) {
      if (e.ctrlKey || e.metaKey) toSource();
      else toJournal();
    } else return;
    e.preventDefault();
  };

  const offered = offer !== null && !text.includes(offer) ? offer : null;
  const empty = !text.trim() && files.length === 0;

  return (
    <main className={`capture-window ${over ? "over" : ""}`} onKeyDown={onKeyDown}>
      <header className="line" data-tauri-drag-region>
        <h1 className="grow" data-tauri-drag-region>
          Capture
        </h1>
        <IconButton tiny label="Close (Escape)" icon={<X aria-hidden />} onClick={hide} />
      </header>
      <textarea
        ref={input}
        className="input capture-text"
        aria-label="What to keep"
        placeholder="A thought, a text or a web address. Files can be dropped here."
        value={text}
        readOnly={busy}
        onChange={(e) => type(e.target.value)}
      />
      {files.length > 0 && (
        <div className="line capture-files">
          {files.map((path) => (
            <Chip
              key={path}
              removeLabel={`Remove ${fileName(path)}`}
              onRemove={busy ? undefined : () => setFiles((have) => have.filter((p) => p !== path))}
            >
              {fileName(path)}
            </Chip>
          ))}
        </div>
      )}
      {offered && !busy && (
        <button
          type="button"
          className="btn ghost small capture-offer"
          onClick={() => {
            type(text.trim() ? `${text.trimEnd()}\n${offered}` : offered);
            setOffer(null);
            input.current?.focus();
          }}
        >
          <ClipboardPaste aria-hidden />
          <span className="ellipsis">
            {asAddress(offered) ? "Use the copied address" : "Use the copied text"}: {offered.slice(0, 200)}
          </span>
        </button>
      )}
      <footer className="line">
        <span
          className={`grow ${note?.tone === "error" ? "error-text" : "secondary line"}`}
          role={note?.tone === "error" ? "alert" : "status"}
        >
          {busy && <LoaderCircle className="spin" aria-hidden />}
          {note?.text}
        </span>
        <button type="button" className="btn small" disabled={busy || empty} onClick={toSource}>
          Add as a source <span className="kbd">Ctrl Enter</span>
        </button>
        <button
          type="button"
          className="btn primary small"
          disabled={busy || !text.trim() || files.length > 0}
          onClick={toJournal}
        >
          Add to journal
        </button>
      </footer>
    </main>
  );
}
