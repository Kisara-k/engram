// At most two ideas the owner already has that bear on the paragraph being written or read. It
// changes only after a pause and says nothing when nothing fits well.
import { Link2, X } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type AtHandIdea } from "../../core/api";
import { useStore } from "../../core/store";
import { IconButton, KindDot } from "../../design/ui";
import { INSERT_LINK, PARAGRAPH, type Paragraph, PAUSE, readParagraph } from "./paragraph";

const KEY = "engram.not-this";
const KEPT = 200;

type Hidden = [note: string, ideas: string[]][];

function hiddenIn(): Hidden {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(stored) ? (stored as Hidden) : [];
  } catch {
    return [];
  }
}

const hiddenFor = (path: string) => hiddenIn().find(([note]) => note === path)?.[1] ?? [];

function hide(path: string, idea: string) {
  const rest = hiddenIn().filter(([note]) => note !== path);
  const next: Hidden = [[path, [...hiddenFor(path), idea]], ...rest];
  localStorage.setItem(KEY, JSON.stringify(next.slice(0, KEPT)));
}

export function AtHand(props: { path: string }) {
  const { path } = props;
  const [found, setFound] = useState<AtHandIdea[]>([]);
  const [writing, setWriting] = useState(false);

  useEffect(() => {
    let timer: number | undefined;
    let last = "";
    let alive = true;
    let turn = 0;
    const look = async (p: Paragraph) => {
      const mine = ++turn;
      // Help that fails is no help: nothing is shown and nothing is said.
      const ideas = p.text.trim()
        ? await api.atHand(path, p.text, p.linked, hiddenFor(path)).catch(() => [])
        : [];
      if (!alive || mine !== turn) return;
      setFound(ideas);
      setWriting(p.writing);
    };
    const onParagraph = (e: Event) => {
      const paragraph = (e as CustomEvent<Paragraph>).detail;
      if (paragraph.path === path) void look(paragraph);
    };
    // An answer that comes while typing goes on would move the panel; the next pause asks again.
    const onKey = () => void turn++;
    const read = () => {
      const text = readParagraph();
      if (!text || text === last) return;
      last = text;
      void look({ path, text, linked: [], writing: false });
    };
    const onScroll = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(read, PAUSE);
    };
    onScroll();
    window.addEventListener(PARAGRAPH, onParagraph);
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("scroll", onScroll, true);
    return () => {
      alive = false;
      window.clearTimeout(timer);
      window.removeEventListener(PARAGRAPH, onParagraph);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("scroll", onScroll, true);
    };
  }, [path]);

  if (found.length === 0) return null;
  const drop = (idea: AtHandIdea) => setFound((all) => all.filter((a) => a !== idea));

  return (
    <section aria-label="At hand">
      <div className="section-label">At hand</div>
      {found.map((a) => (
        <div key={a.idea.path} className="conn-row">
          <button
            type="button"
            className="conn"
            onClick={() => void useStore.getState().openPeek(a.idea.path)}
          >
            <span className="conn-title with-mark">
              <KindDot kind={a.idea.kind} />
              <span className="conn-name">{a.idea.name}</span>
            </span>
            <span className="conn-context">{a.reason}</span>
          </button>
          {writing && (
            <IconButton
              tiny
              label={`Insert link to ${a.idea.name}`}
              title="Insert link"
              icon={<Link2 aria-hidden />}
              onClick={() => {
                window.dispatchEvent(new CustomEvent(INSERT_LINK, { detail: { path, link: a.link } }));
                drop(a);
              }}
            />
          )}
          <IconButton
            tiny
            label={`Not this: ${a.idea.name}`}
            title="Not this, in this note"
            icon={<X aria-hidden />}
            onClick={() => {
              hide(path, a.idea.path);
              drop(a);
            }}
          />
        </div>
      ))}
    </section>
  );
}
