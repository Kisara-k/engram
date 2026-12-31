// Reading the text of a source: one calm column, the chapters of a book, the ideas beside the
// passages they rest on, and what can be done with a selected passage. The place is kept.
import { ArrowLeft, ChevronLeft, ChevronRight, CornerUpLeft, FileText, X } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage, type Beside, type NoteDoc, type Reading } from "../../core/api";
import {
  dropReadingPlace,
  finishedTexts,
  finishReading,
  keepReadingPlace,
  readingPlace,
} from "../../core/reading";
import { useStore } from "../../core/store";
import { parseFrontmatter } from "../../core/text";
import { ErrorState, IconButton, KindDot, LoadingRows, Menu } from "../../design/ui";
import { ConflictDialog } from "../history/ConflictDialog";
import { useUndoRequests } from "../history/useUndoRequests";
import { MakeIdea } from "./MakeIdea";
import { atEnd, blockAt, partAt, pieceOfAnchor, pieceOfPlace, topPiece } from "./place";
import { ReadingText } from "./ReadingText";
import { SelectionBar, useMarked } from "./SelectionBar";
import { quoteOf } from "./selection";
import { groupPieces, splitText } from "./split";
import "./reader.css";

/** How often the place is written while scrolling, and how long a landing stays lit. */
const KEEP_EVERY = 400;
const LIT_FOR = 2500;
/** Paragraphs read on from a landing after which it is reading, and no longer looking something up. */
const READ_ON = 12;

/** A jump to a passage: where it landed, and the piece it started from, or another view. */
interface Jump {
  at: number;
  from: number | "away";
}

export function ReaderView(props: { path: string; onRaw: () => void }) {
  const { path } = props;
  const revision = useStore((s) => s.revision);
  const place = useStore((s) => s.place);
  const trail = useStore((s) => s.trail);
  const { open, back, go, fail, toast, ask, flushPath } = useStore.getState();
  const [doc, setDoc] = useState<NoteDoc | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [reading, setReading] = useState<Reading | null>(null);
  const [wanted, setWanted] = useState<{ at: number; lit: boolean } | null>(null);
  const [lit, setLit] = useState<number | null>(null);
  const [jump, setJump] = useState<Jump | null>(null);
  const [making, setMaking] = useState<{ block: string; quote: string } | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const undo = useUndoRequests(() => void useStore.getState().refresh());

  useEffect(() => {
    let alive = true;
    api.read(path).then(
      (found) => {
        if (!alive) return;
        setDoc((now) => (now?.hash === found.hash ? now : found));
        setError(null);
      },
      (e) => alive && setError(errorMessage(e)),
    );
    // Without it the text can still be read.
    api.reading(path).then(
      (found) => alive && setReading(found),
      () => {},
    );
    return () => {
      alive = false;
    };
  }, [path, revision, attempt]);

  const parts = reading?.parts ?? [];
  const now = parts.findIndex((p) => p.path === path);
  const inParts = parts.length > 1;
  const content = doc?.content;
  const { title, pieces, groups } = useMemo(() => {
    const found = content === undefined ? [] : splitText(parseFrontmatter(content).body);
    // The text opens with its title, which stands over the column.
    const first = found[0]?.level === 1 || found[0]?.level === 2 ? found.shift()! : null;
    return {
      title: first?.text.replace(/^\s*#+\s*/, "") ?? null,
      pieces: found,
      groups: groupPieces(found),
    };
  }, [content]);
  const beside = useMemo(() => {
    const out = new Map<string, Beside[]>();
    for (const one of reading?.beside ?? []) out.set(one.block, [...(out.get(one.block) ?? []), one]);
    return out;
  }, [reading]);

  // Keeping the place -------------------------------------------------------------------------

  const state = useRef({ pieces, jump });
  state.current = { pieces, jump };
  /** Writes down where the reader is, unless they are only looking something up. */
  const keep = useCallback(() => {
    const box = scroller.current;
    if (!box) return;
    const { pieces, jump } = state.current;
    const at = topPiece(box);
    if (jump) {
      if (at === null || at < jump.at + READ_ON) return;
      setJump(null);
      // Coming back later means the place, not the passage once looked up.
      const { place, set } = useStore.getState();
      if (place.at === "item" && place.path === path) set({ place: { at: "item", path } });
    }
    if (atEnd(box)) return finishReading(path);
    if (at === null) return;
    const block = blockAt(pieces, at);
    if (at === 0 || !block) dropReadingPlace(path);
    else keepReadingPlace({ path, block, part: partAt(pieces, at), at: Date.now() });
  }, [path]);

  const timer = useRef<number | undefined>(undefined);
  const onScroll = () => {
    if (timer.current !== undefined) return;
    timer.current = window.setTimeout(() => {
      timer.current = undefined;
      keep();
    }, KEEP_EVERY);
  };
  /** The last stretch of scrolling, when the view is left before it was written. */
  const keepNow = useCallback(() => {
    if (timer.current === undefined) return;
    window.clearTimeout(timer.current);
    timer.current = undefined;
    keep();
  }, [keep]);
  useLayoutEffect(() => keepNow, [keepNow]);

  // Going to a place --------------------------------------------------------------------------

  const ready = pieces.length > 0;
  const anchor = place.at === "item" && place.path === path ? place.anchor : undefined;
  const handled = useRef<unknown>(null);
  useLayoutEffect(() => {
    if (!ready || handled.current === place) return;
    const opened = handled.current === null;
    handled.current = place;
    const { pieces } = state.current;
    const kept = readingPlace(path);
    // A link to the kept place itself goes on reading there.
    const at = anchor && anchor !== `^${kept?.block}` ? pieceOfAnchor(pieces, anchor) : null;
    if (at !== null) {
      const from = opened ? "away" : ((scroller.current && topPiece(scroller.current)) ?? 0);
      setJump({ at, from });
      setWanted({ at, lit: true });
    } else if (opened && kept) setWanted({ at: pieceOfPlace(pieces, kept), lit: false });
  }, [ready, place, anchor, path]);

  // Drawn by now: the text puts the wanted piece on screen first.
  useLayoutEffect(() => {
    if (!wanted) return;
    const box = scroller.current;
    const show = () => box?.querySelector(`[data-at="${wanted.at}"]`)?.scrollIntoView({ block: "start" });
    show();
    // Once more when what stands above has taken its real height.
    const frame = requestAnimationFrame(show);
    if (wanted.lit) setLit(wanted.at);
    const dark = window.setTimeout(() => setLit(null), LIT_FOR);
    return () => {
      cancelAnimationFrame(frame);
      window.clearTimeout(dark);
    };
  }, [wanted]);

  // The keys scroll the text from the start.
  useEffect(() => {
    if (ready && document.activeElement === document.body) scroller.current?.focus({ preventScroll: true });
  }, [ready]);

  const stay = () => {
    setJump(null);
    useStore.getState().set({ place: { at: "item", path } });
  };
  const goBack = () => {
    if (!jump) return;
    if (jump.from === "away") return void back();
    setWanted({ at: jump.from, lit: false });
    stay();
  };

  const openPart = (to: string) => {
    if (scroller.current && !jump && atEnd(scroller.current)) finishReading(path);
    else keepNow();
    void open(to);
  };

  // Selected text -----------------------------------------------------------------------------

  const { marked, click, close } = useMarked(scroller);
  const highlight = async () => {
    if (!marked) return;
    const { selected, highlighted } = marked;
    close();
    try {
      await flushPath(path);
      if (!highlighted) return void (await api.highlightAdd(path, selected));
      const request = await api.highlightRemove(path, selected[0].block, selected[0].near);
      toast(
        "The highlight is removed.",
        "ok",
        request === null ? undefined : { label: "Undo", run: () => void undo.undo([request]) },
      );
    } catch (e) {
      fail(e);
    }
  };
  const askAbout = () => {
    if (!marked) return;
    keepNow();
    const link = `[[${path.replace(/\.md$/, "")}#^${marked.selected[0].block}|${name}]]`;
    void ask(`About this passage from ${link}:\n\n> ${quoteOf(marked.selected)}\n\n`);
  };

  // -------------------------------------------------------------------------------------------

  const source = reading?.source ?? null;
  const name = title ?? doc?.meta.name ?? "";
  const headings = pieces.flatMap((p, at) => (p.level > 0 ? [{ ...p, at }] : []));
  const finished = finishedTexts();
  const previous = inParts ? parts[now - 1] : undefined;
  const next = inParts ? parts[now + 1] : undefined;
  const away = {
    label: "Back",
    onClick: () => void (trail.length ? back() : go({ at: "home" })),
  };

  if (error && !doc)
    return (
      <section className="panel card flush" aria-label="Reading">
        <ErrorState
          title="This text cannot be shown."
          reason={error}
          actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }, away]}
        />
      </section>
    );

  return (
    <section className="panel card flush reading" aria-label="Reading">
      <div className="note-head">
        <IconButton
          className="note-back"
          label="Back (Alt+Left)"
          icon={<ArrowLeft aria-hidden />}
          disabled={trail.length === 0}
          onClick={() => void back()}
        />
        {inParts && (
          <>
            <IconButton
              label={previous ? `Previous: ${previous.title}` : "Previous chapter"}
              icon={<ChevronLeft aria-hidden />}
              disabled={!previous}
              onClick={() => previous && openPart(previous.path)}
            />
            <Menu
              label="Chapters"
              className="read-menu"
              icon={
                <span>
                  Chapter {now + 1} of {parts.length}
                </span>
              }
              items={parts.map((p, i) => ({
                label: `${i + 1}. ${p.title}${p.path !== path && finished.includes(p.path) ? " (read)" : ""}`,
                checked: p.path === path,
                onSelect: () => p.path !== path && openPart(p.path),
              }))}
            />
            <IconButton
              label={next ? `Next: ${next.title}` : "Next chapter"}
              icon={<ChevronRight aria-hidden />}
              disabled={!next}
              onClick={() => next && openPart(next.path)}
            />
          </>
        )}
        {headings.length > 2 && (
          <Menu
            label="Contents"
            className="read-menu"
            icon={<span>Contents</span>}
            items={headings.map((h, i) => ({
              // Two sections may have one name.
              label: `${i + 1}. ${h.text.replace(/^\s*#+\s*/, "")}`,
              onSelect: () => {
                setJump({ at: h.at, from: (scroller.current && topPiece(scroller.current)) ?? 0 });
                setWanted({ at: h.at, lit: false });
              },
            }))}
          />
        )}
        <IconButton label="Open as a note" icon={<FileText aria-hidden />} onClick={props.onRaw} />
      </div>
      <div
        ref={scroller}
        className="reading-body"
        tabIndex={-1}
        onScroll={onScroll}
        onClick={(e) => click(e.target as Element)}
      >
        {!doc ? (
          <LoadingRows shape="text" />
        ) : (
          <div className={beside.size > 0 ? "reading-column with-notes" : "reading-column"}>
            <header className="reading-title">
              <div className="note-eyebrow">
                <KindDot kind="source" />
                {source ? (
                  <button type="button" className="reading-source" onClick={() => void open(source.path)}>
                    {source.name}
                  </button>
                ) : (
                  "Source text"
                )}
              </div>
              <h1 className="note-title">{name}</h1>
            </header>
            <div className="reader reading-text">
              {pieces.length === 0 ? (
                <p className="page-muted">This text is empty.</p>
              ) : (
                <ReadingText
                  groups={groups}
                  path={path}
                  beside={beside}
                  wanted={wanted?.at ?? 0}
                  lit={lit}
                  onLeave={keepNow}
                />
              )}
            </div>
            {inParts && (
              <nav className="reading-turn" aria-label="Chapters">
                {previous && (
                  <button type="button" className="btn ghost" onClick={() => openPart(previous.path)}>
                    <ChevronLeft aria-hidden /> {previous.title}
                  </button>
                )}
                {next && (
                  <button type="button" className="btn next" onClick={() => openPart(next.path)}>
                    {next.title} <ChevronRight aria-hidden />
                  </button>
                )}
              </nav>
            )}
          </div>
        )}
        {marked && (
          <SelectionBar
            marked={marked}
            onHighlight={() => void highlight()}
            onIdea={() => {
              setMaking({ block: marked.selected[0].block, quote: quoteOf(marked.selected) });
              close();
            }}
            onAsk={askAbout}
          />
        )}
      </div>
      {jump && (jump.from !== "away" || trail.length > 0) && (
        <div className="read-back">
          <button type="button" className="btn small" onClick={goBack}>
            <CornerUpLeft aria-hidden /> Back to where you were
          </button>
          <IconButton tiny label="Stay here" icon={<X aria-hidden />} onClick={stay} />
        </div>
      )}
      {making && <MakeIdea path={path} {...making} onClose={() => setMaking(null)} />}
      {undo.conflict && (
        <ConflictDialog
          conflict={undo.conflict}
          onKeep={(keep) => void undo.keep(keep)}
          onClose={undo.close}
        />
      )}
    </section>
  );
}
