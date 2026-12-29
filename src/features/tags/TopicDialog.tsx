// Renaming a topic, merging it into another or nesting it under one. Which items change is shown
// before anything does.
import { useEffect, useId, useMemo, useState } from "react";
import { api, type TagNode, type TagPreview } from "../../core/api";
import { errorMessage } from "../../core/api/app";
import { useStore } from "../../core/store";
import { titleOf } from "../../core/text";
import { SuggestInput } from "../../design/SuggestInput";
import { Dialog, KindDot, type MenuItem } from "../../design/ui";

export interface Change {
  task: "rename" | "merge" | "nest";
  node: TagNode;
  /** What the field holds at first. */
  to?: string;
}

const WORDS = {
  rename: { title: "Rename", label: "New name", action: "Rename" },
  merge: { title: "Merge", label: "Into", action: "Merge" },
  nest: { title: "Nest", label: "Under", action: "Nest" },
};
/** Names listed before the rest is only counted. */
const LISTED = 200;

const items = (count: number) => (count === 1 ? "1 item" : `${count} items`);
const parentOf = (tag: string) => tag.split("/").slice(0, -1).join("/");

export const topicMenu = (node: TagNode, onChange: (change: Change) => void): MenuItem[] => [
  { label: "Rename", onSelect: () => onChange({ task: "rename", node }) },
  { label: "Merge into another topic", onSelect: () => onChange({ task: "merge", node }) },
  { label: "Nest under another topic", onSelect: () => onChange({ task: "nest", node }) },
];

/** The topic and everything under it. */
export const within = (tag: string, top: string) => tag === top || tag.startsWith(`${top}/`);

function flat(nodes: TagNode[]): string[] {
  return nodes.flatMap((n) => [n.tag, ...flat(n.children)]);
}

export function TopicDialog(props: {
  change: Change;
  tree: TagNode[];
  onDone: (to: string, result: { notes: number; request: number }) => void;
  onClose: () => void;
}) {
  const { node, task } = props.change;
  const words = WORDS[task];
  const form = useId();
  const [typed, setTyped] = useState(props.change.to ?? (task === "rename" ? node.tag : ""));
  const [busy, setBusy] = useState(false);
  const [seen, setSeen] = useState<{ to: string; found?: TagPreview; error?: string } | null>(null);

  const others = useMemo(
    () =>
      flat(props.tree).filter(
        (tag) => !within(tag, node.tag) && !(task === "nest" && tag === parentOf(node.tag)),
      ),
    [props.tree, node.tag, task],
  );
  const name = typed.trim().replace(/^#/, "").replace(/\s+/g, "-");
  const known = others.find((tag) => tag === name.toLowerCase());
  const under = known ?? name;
  let to = name;
  if (task === "merge") to = known ?? "";
  // Nothing under "Under" is the top level.
  if (task === "nest") to = under ? `${under}/${node.name}` : node.name;
  if (task === "nest" && under && within(under.toLowerCase(), node.tag)) to = "";
  if (to === node.tag) to = "";

  useEffect(() => {
    if (!to) return setSeen(null);
    let live = true;
    const timer = window.setTimeout(() => {
      api
        .tagRenamePreview(node.tag, to)
        .then((found) => live && setSeen({ to, found }))
        .catch((e) => live && setSeen({ to, error: errorMessage(e) }));
    }, 150);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [node.tag, to]);
  const preview = seen?.to === to ? seen?.found : undefined;
  const error = seen?.to === to ? seen?.error : undefined;

  const submit = async () => {
    if (!preview || busy) return;
    setBusy(true);
    try {
      // What is typed is written first, so that no open editor saves the old name back.
      await useStore.getState().flushAll();
      const result = await api.tagRename(node.tag, to);
      await useStore.getState().refresh();
      props.onDone(to, result);
      props.onClose();
    } catch (e) {
      setSeen({ to, error: errorMessage(e) });
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={`${words.title} #${node.tag}`}
      narrow
      onClose={props.onClose}
      foot={
        <>
          <button type="button" className="btn ghost" onClick={props.onClose}>
            Cancel
          </button>
          <button type="submit" form={form} className="btn primary" disabled={!preview || busy}>
            {preview?.joins ? "Merge" : words.action}
          </button>
        </>
      }
    >
      <form
        id={form}
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <label className="field">
          {words.label}
          {task === "rename" ? (
            <input
              className="input"
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
              spellCheck={false}
            />
          ) : (
            <SuggestInput
              aria-label={words.label}
              placeholder="Find a topic"
              value={typed}
              onChange={setTyped}
              suggestions={others}
            />
          )}
          {task === "nest" && parentOf(node.tag) && (
            <span className="hint">Leave empty to put it on the top level.</span>
          )}
        </label>
        {preview && (
          <div className="topic-preview">
            <p className="secondary" role="status">
              {items(preview.items.length)} will change and carry #{to}
              {node.children.length > 0 ? ", with the topics nested below this one" : ""}.
              {preview.joins ? ` #${to} exists already, so the two become one topic.` : ""}
            </p>
            <ul aria-label="Items that will change" tabIndex={0}>
              {preview.items.slice(0, LISTED).map((item) => (
                <li key={item.path}>
                  <KindDot kind={item.kind} />
                  <span className="ellipsis">{titleOf(item.name, item.kind)}</span>
                </li>
              ))}
              {preview.items.length > LISTED && (
                <li className="faint">and {items(preview.items.length - LISTED)} more</li>
              )}
            </ul>
          </div>
        )}
        {error && (
          <p className="error-text" role="alert">
            {error}
          </p>
        )}
      </form>
    </Dialog>
  );
}
