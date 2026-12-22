// The topic tree: arrows move and open levels, Enter opens a topic, F2 renames it.
import { ChevronRight, Pencil } from "lucide-react";
import { type KeyboardEvent, useRef, useState } from "react";
import type { TagNode } from "../../core/api";
import { useStore } from "../../core/store";
import { IconButton } from "../../design/ui";

export type TopicSort = "name" | "count";

const sorted = (nodes: TagNode[], sort: TopicSort) =>
  [...nodes].sort((a, b) => (sort === "count" && b.count - a.count) || a.name.localeCompare(b.name));

export function TopicTree(props: { nodes: TagNode[]; sort: TopicSort; onRename: (node: TagNode) => void }) {
  const [open, setOpen] = useState<Set<string>>(new Set());
  const [at, setAt] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const shown: { node: TagNode; level: number; parent: string | null }[] = [];
  const walk = (nodes: TagNode[], level: number, parent: string | null) => {
    for (const node of sorted(nodes, props.sort)) {
      shown.push({ node, level, parent });
      if (open.has(node.tag)) walk(node.children, level + 1, node.tag);
    }
  };
  walk(props.nodes, 1, null);
  const current = shown.some((s) => s.node.tag === at) ? at : (shown[0]?.node.tag ?? null);

  const toggle = (tag: string, to: boolean) =>
    setOpen((now) => {
      const next = new Set(now);
      if (to) next.add(tag);
      else next.delete(tag);
      return next;
    });
  const focus = (tag: string | null | undefined) => {
    if (!tag) return;
    setAt(tag);
    box.current?.querySelector<HTMLElement>(`[data-tag="${CSS.escape(tag)}"]`)?.focus();
  };
  const go = (tag: string) => void useStore.getState().go({ at: "topic", topic: tag });

  const onKey = (e: KeyboardEvent, i: number) => {
    if (e.target !== e.currentTarget) return;
    const { node, parent } = shown[i];
    const actions: Record<string, () => void> = {
      ArrowDown: () => focus(shown[i + 1]?.node.tag),
      ArrowUp: () => focus(shown[i - 1]?.node.tag),
      Home: () => focus(shown[0]?.node.tag),
      End: () => focus(shown[shown.length - 1]?.node.tag),
      ArrowRight: () => {
        if (node.children.length === 0) return;
        if (open.has(node.tag)) focus(shown[i + 1]?.node.tag);
        else toggle(node.tag, true);
      },
      ArrowLeft: () => (open.has(node.tag) ? toggle(node.tag, false) : focus(parent)),
      Enter: () => go(node.tag),
      F2: () => props.onRename(node),
    };
    if (!actions[e.key]) return;
    e.preventDefault();
    actions[e.key]();
  };

  return (
    <div ref={box} className="topic-tree" role="tree" aria-label="Topics">
      {shown.map(({ node, level }, i) => {
        const expandable = node.children.length > 0;
        return (
          <div
            key={node.tag}
            role="treeitem"
            aria-level={level}
            aria-expanded={expandable ? open.has(node.tag) : undefined}
            aria-label={`${node.name}, ${node.count}`}
            data-tag={node.tag}
            tabIndex={current === node.tag ? 0 : -1}
            className="topic-row reveal-group"
            style={{ ["--depth" as string]: level - 1 }}
            onFocus={() => setAt(node.tag)}
            onClick={() => go(node.tag)}
            onKeyDown={(e) => onKey(e, i)}
          >
            <span
              className={`topic-twist${open.has(node.tag) ? " open" : ""}`}
              aria-hidden
              onClick={(e) => {
                if (!expandable) return;
                e.stopPropagation();
                toggle(node.tag, !open.has(node.tag));
              }}
            >
              {expandable && <ChevronRight />}
            </span>
            <span className="ellipsis">{node.name}</span>
            <span className="faint">{node.count}</span>
            <span className="grow" />
            <IconButton
              tiny
              className="reveal"
              label={`Rename or merge ${node.tag}`}
              icon={<Pencil aria-hidden />}
              onClick={(e) => {
                e.stopPropagation();
                props.onRename(node);
              }}
            />
          </div>
        );
      })}
    </div>
  );
}
