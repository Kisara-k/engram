// The card components xyflow draws: text, note or file, link, group and unknown.
import { Handle, NodeResizer, Position, type NodeProps } from "@xyflow/react";
import { FileQuestion, FileText, Image as ImageIcon, Link2 } from "lucide-react";
import { createContext, use, useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Markdown } from "../../../design/Markdown";
import { KindDot } from "../../../design/ui";
import { NoteEditor, type NoteEditorHandle } from "../../notes/editor/NoteEditor";
import { GRID, type CanvasNode } from "../model";
import { cssColor, type CardNode } from "./flow";

export interface NotePreview {
  title: string;
  /** The start of the note, in Markdown. */
  excerpt: string;
  /** What the item is, for its dot. */
  kind?: string;
}

export interface CardEnv {
  locked: boolean;
  revision: number;
  editingId: string | null;
  draft(): string;
  setDraft(value: string): void;
  finishEdit(): void;
  activate(card: CanvasNode): void;
  readNote(file: string, subpath?: string): Promise<NotePreview | null>;
  imageUrl(file: string): string | null;
}

export const CardContext = createContext<CardEnv | null>(null);
const useCardEnv = () => use(CardContext)!;

/**
 * A card's text scrolls with the wheel only while the card is selected, so the wheel otherwise pans.
 * Chrome would make a scrolling box a Tab stop of its own; the card is the stop.
 */
const bodyProps = (selected: boolean) => ({
  className: `canvas-body${selected ? " nowheel" : ""}`,
  tabIndex: -1,
});

const SIDES = [
  ["top", Position.Top],
  ["right", Position.Right],
  ["bottom", Position.Bottom],
  ["left", Position.Left],
] as const;

/** Colour, resize handles (on hover and selection) and the four connection points. */
function Card(props: { card: CanvasNode; selected: boolean; className: string; children: ReactNode }) {
  const env = useCardEnv();
  const [over, setOver] = useState(false);
  const color = cssColor(props.card.color);
  return (
    <div
      className={`canvas-card ${props.className}${color ? " colored" : ""}`}
      style={color ? ({ "--card-color": color } as CSSProperties) : undefined}
      onMouseEnter={() => setOver(true)}
      onMouseLeave={() => setOver(false)}
      onDoubleClick={() => env.activate(props.card)}
    >
      {!env.locked && (props.selected || over) && <NodeResizer minWidth={GRID * 2} minHeight={GRID * 2} />}
      {props.children}
      {SIDES.map(([side, position]) => (
        <Handle key={side} id={side} type="source" position={position} isConnectable={!env.locked} />
      ))}
    </div>
  );
}

const read = (text: string, from: string) => (
  <div className="reader">
    <Markdown text={text} from={from} embedded />
  </div>
);

/** The text of a card, written in the note editor. */
function CardText() {
  const env = useCardEnv();
  const editor = useRef<NoteEditorHandle>(null);
  const [text] = useState(() => env.draft());
  useEffect(() => editor.current?.focusEnd(), []);
  return (
    <div
      className="canvas-editor nodrag nopan nowheel nokey"
      aria-label="Card text"
      role="group"
      onBlur={(e) => {
        const box = e.currentTarget;
        // Decided a frame later: moving within the editor (its completion list included) is not
        // leaving it, and neither is the editor being rebuilt in place.
        requestAnimationFrame(() => {
          if (box.isConnected && !box.contains(document.activeElement)) env.finishEdit();
        });
      }}
    >
      <NoteEditor
        ref={editor}
        path="Card.md"
        text={text}
        hash=""
        mode="live"
        onChange={(value) => env.setDraft(value)}
        onSaved={() => {}}
      />
    </div>
  );
}

function TextCard({ data, selected }: NodeProps<CardNode>) {
  const env = useCardEnv();
  const card = data.card;
  const editing = env.editingId === card.id;
  return (
    <Card card={card} selected={!!selected} className="canvas-text">
      {editing ? (
        <CardText />
      ) : (
        <div {...bodyProps(!!selected)}>
          {card.text ? read(card.text, "Card.md") : <span className="canvas-faint">Empty card</span>}
        </div>
      )}
    </Card>
  );
}

const IMAGE = /\.(png|jpe?g|gif|webp|svg|bmp|avif)$/i;
const baseName = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/i, "");

function NoteBody({ card, selected }: { card: CanvasNode; selected: boolean }) {
  const env = useCardEnv();
  const file = card.file!;
  const [state, setState] = useState<{ key: string; note: NotePreview | null | "failed" }>();
  const key = `${file}${card.subpath ?? ""}`;
  const { readNote, revision } = env;
  useEffect(() => {
    let current = true;
    readNote(file, card.subpath).then(
      (note) => current && setState({ key, note }),
      () => current && setState({ key, note: "failed" }),
    );
    return () => void (current = false);
  }, [readNote, file, card.subpath, key, revision]);
  const note = state?.key === key ? state.note : undefined;
  return (
    <>
      <div className="canvas-title">
        {note && note !== "failed" && note.kind ? <KindDot kind={note.kind} /> : <FileText aria-hidden />}
        <span>{note && note !== "failed" ? note.title : baseName(file)}</span>
      </div>
      {card.subpath && <div className="canvas-meta">{card.subpath.replace(/^#\^?/, "")}</div>}
      <div {...bodyProps(selected)}>
        {note === null && <span className="canvas-faint">This note is gone: {file}</span>}
        {note === "failed" && <span className="canvas-faint">The note could not be read.</span>}
        {note && note !== "failed" && read(note.excerpt, file)}
      </div>
    </>
  );
}

function FileCard({ data, selected }: NodeProps<CardNode>) {
  const env = useCardEnv();
  const card = data.card;
  const file = card.file!;
  const image = IMAGE.test(file) ? env.imageUrl(file) : null;
  // The address of a picture that could not be loaded.
  const [gone, setGone] = useState<string | null>(null);
  let body: ReactNode;
  if (image && gone !== image)
    body = <img src={image} alt={baseName(file)} draggable={false} onError={() => setGone(image)} />;
  else if (image)
    body = (
      <>
        <div className="canvas-title">
          <ImageIcon aria-hidden />
          <span>{baseName(file)}</span>
        </div>
        <div className="canvas-body">
          <span className="canvas-faint">This picture is gone: {file}</span>
        </div>
      </>
    );
  else if (/\.md$/i.test(file)) body = <NoteBody card={card} selected={!!selected} />;
  else
    body = (
      <div className="canvas-title">
        {IMAGE.test(file) ? <ImageIcon aria-hidden /> : <FileText aria-hidden />}
        <span>{baseName(file)}</span>
      </div>
    );
  return (
    <Card
      card={card}
      selected={!!selected}
      className={image && gone !== image ? "canvas-image" : "canvas-file"}
    >
      {body}
    </Card>
  );
}

const host = (url: string) => {
  try {
    return new URL(url).host || url;
  } catch {
    return url;
  }
};

function LinkCard({ data, selected }: NodeProps<CardNode>) {
  const env = useCardEnv();
  const card = data.card;
  return (
    <Card card={card} selected={!!selected} className="canvas-link">
      <div className="canvas-title">
        <Link2 aria-hidden />
        <span>{host(card.url!)}</span>
      </div>
      <div className="canvas-body">
        <button type="button" className="canvas-url nodrag" onClick={() => env.activate(card)}>
          {card.url}
        </button>
      </div>
    </Card>
  );
}

function GroupCard({ data, selected }: NodeProps<CardNode>) {
  const env = useCardEnv();
  const card = data.card;
  return (
    <Card card={card} selected={!!selected} className="canvas-group">
      {/* The inside lets the pointer through; these strips and the label take hold of the group. */}
      {SIDES.map(([side]) => (
        <span key={side} className={`canvas-grip ${side}`} aria-hidden />
      ))}
      {env.editingId === card.id ? (
        <input
          className="canvas-group-label nodrag nopan nokey"
          aria-label="Group name"
          defaultValue={env.draft()}
          autoFocus
          onFocus={(e) => e.target.select()}
          onChange={(e) => env.setDraft(e.target.value)}
          onBlur={() => env.finishEdit()}
        />
      ) : (
        <div className="canvas-group-label">{card.label || "Group"}</div>
      )}
    </Card>
  );
}

function UnknownCard({ data, selected }: NodeProps<CardNode>) {
  const card = data.card;
  return (
    <Card card={card} selected={!!selected} className="canvas-unknown">
      <div className="canvas-title">
        <FileQuestion aria-hidden />
        <span>{card.type}</span>
      </div>
      <div className="canvas-body canvas-faint">
        This kind of card is not shown here. It is kept as it is.
      </div>
    </Card>
  );
}

export const nodeTypes = {
  text: TextCard,
  file: FileCard,
  link: LinkCard,
  group: GroupCard,
  unknown: UnknownCard,
};
