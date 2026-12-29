// A quiet hint above the topics about pairs that look the same, at most three at a time.
import { useMemo, useState } from "react";
import type { TagNode } from "../../core/api";
import { alikeTopics, keepApart, loadApart } from "./alike";

const SHOWN = 3;

export function AlikeTopics(props: { tree: TagNode[]; onMerge: (node: TagNode, into: string) => void }) {
  const [apart, setApart] = useState(loadApart);
  const found = useMemo(() => alikeTopics(props.tree, apart).slice(0, SHOWN), [props.tree, apart]);
  if (found.length === 0) return null;
  return (
    <ul className="alike-topics" aria-label="Topics that look the same">
      {found.map((pair) => {
        const { node, into } = pair;
        const names = `#${node.tag} and #${into.tag}`;
        return (
          <li key={node.tag}>
            <span className="secondary">{names} look the same.</span>
            <button
              type="button"
              className="btn ghost"
              aria-label={`Merge ${names}`}
              onClick={() => props.onMerge(node, into.tag)}
            >
              Merge
            </button>
            <button
              type="button"
              className="btn ghost"
              aria-label={`${names} are not the same`}
              onClick={() => setApart((now) => keepApart(now, pair))}
            >
              Not the same
            </button>
          </li>
        );
      })}
    </ul>
  );
}
