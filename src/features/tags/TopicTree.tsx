// The topic tree: arrows move and open levels, Enter opens a topic, F2 renames it. The row's menu
// renames, merges and nests; dragging a topic onto another nests it there.
import { ChevronRight } from "lucide-react";
import { type KeyboardEvent, useCallback, useRef, useState } from "react";
import type { TagNode } from "../../core/api";
import { useStore } from "../../core/store";
import { Menu, MenuList, type MenuPlace } from "../../design/ui";
import { useTopicDrag } from "./drag";
import { type Change, topicMenu, within } from "./TopicDialog";

export type TopicSort = "name" | "count";

const sorted = (nodes: TagNode[], sort: TopicSort) =>
  [...nodes].sort((a, b) => (sort === "count" && b.count - a.count) || a.name.localeCompare(b.name));

const parentOf = (tag: string) => tag.split("/").slice(0, -1).join("/");
/** Not into itself, and not where it is. */
const canNest = (tag: string, under: string) => !within(under, tag) && under !== parentOf(tag);

export function TopicTree(props: { nodes: TagNode[]; sort: TopicSort; onChange: (change: Change) => void }) {
  const { onChange } = props;
  const [menu, setMenu] = useState<{ node: TagNode; at: MenuPlace } | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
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
  const { drag, start, clicked } = useTopicDrag(canNest, (tag, onto) => {
    const node = shown.find((s) => s.node.tag === tag)?.node;
    if (node) onChange({ task: "nest", node, to: onto });
  });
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
      F2: () => onChange({ task: "rename", node }),
    };
    if (!actions[e.key]) return;
    e.preventDefault();
    actions[e.key]();
  };

  return (
    <div
      ref={box}
      className={`topic-tree${drag ? " dragging" : ""}${drag?.over === "" ? " drop" : ""}`}
      role="tree"
      aria-label="Topics"
    >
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
            className={`topic-row reveal-group${drag?.tag === node.tag ? " dragged" : ""}${drag?.over === node.tag ? " drop" : ""}`}
            style={{ ["--depth" as string]: level - 1 }}
            onFocus={() => setAt(node.tag)}
            onPointerDown={(e) => start(e, node.tag)}
            onClick={() => clicked() && go(node.tag)}
            onContextMenu={(e) => {
              e.preventDefault();
              const row = e.currentTarget.getBoundingClientRect();
              // The menu key has no place of its own.
              const place =
                e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : { x: row.left, y: row.bottom };
              setMenu({ node, at: place });
            }}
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
            <span className="truncate">{node.name}</span>
            <span className="faint">{node.count}</span>
            <span className="grow" />
            {/* The menu is drawn elsewhere, but its clicks and keys would reach the row. */}
            <span
              onClick={(e) => e.stopPropagation()}
              onContextMenu={(e) => e.stopPropagation()}
              onPointerDown={(e) => e.stopPropagation()}
            >
              <Menu tiny className="reveal" label={`Change ${node.tag}`} items={topicMenu(node, onChange)} />
            </span>
          </div>
        );
      })}
      {menu && (
        <MenuList
          label={`Change ${menu.node.tag}`}
          items={topicMenu(menu.node, onChange)}
          at={menu.at}
          onClose={closeMenu}
        />
      )}
    </div>
  );
}
