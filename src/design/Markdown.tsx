// Rendered Markdown with clickable [[wikilinks]] and #tags. Raw HTML in notes is not rendered.
import { openUrl } from "@tauri-apps/plugin-opener";
import { memo } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { useStore } from "../core/store";
import { inlineParts } from "../core/text";

interface MdNode {
  type: string;
  value?: string;
  url?: string;
  children?: MdNode[];
}

const SKIP = new Set(["code", "inlineCode", "link", "linkReference", "definition", "html", "yaml"]);

function expand(node: MdNode) {
  if (!node.children) return;
  const out: MdNode[] = [];
  for (const child of node.children) {
    if (child.type === "text" && child.value) {
      for (const part of inlineParts(child.value)) {
        if (part.type === "text") out.push({ type: "text", value: part.value });
        else if (part.type === "link")
          out.push({
            type: "link",
            url: `#wikilink/${encodeURIComponent(part.target)}`,
            children: [{ type: "text", value: part.label }],
          });
        else
          out.push({
            type: "link",
            url: `#tag/${encodeURIComponent(part.tag)}`,
            children: [{ type: "text", value: `#${part.tag}` }],
          });
      }
    } else {
      if (!SKIP.has(child.type)) expand(child);
      out.push(child);
    }
  }
  node.children = out;
}

const remarkWiki = () => (tree: MdNode) => expand(tree);

export const Markdown = memo(function Markdown(props: {
  text: string;
  /** The note the text belongs to; links resolve as seen from it. */
  from: string;
  /** Lowercased targets known not to exist, shown differently. */
  missing?: Set<string>;
}) {
  const openTarget = useStore((s) => s.openTarget);
  const set = useStore((s) => s.set);
  return (
    <ReactMarkdown
      remarkPlugins={[remarkGfm, remarkWiki]}
      components={{
        a({ href, children }) {
          if (href?.startsWith("#wikilink/")) {
            const target = decodeURIComponent(href.slice(10));
            const missing = props.missing?.has(target.toLowerCase());
            return (
              <a
                href="#"
                className={`wikilink ${missing ? "missing" : ""}`}
                title={missing ? `${target} does not exist yet. Click to create it.` : target}
                onClick={(e) => {
                  e.preventDefault();
                  void openTarget(target, props.from);
                }}
              >
                {children}
              </a>
            );
          }
          if (href?.startsWith("#tag/")) {
            const tag = decodeURIComponent(href.slice(5));
            return (
              <a
                href="#"
                className="tag"
                onClick={(e) => {
                  e.preventDefault();
                  set({ tagFilter: tag, view: "notes" });
                }}
              >
                {children}
              </a>
            );
          }
          return (
            <a
              href={href}
              onClick={(e) => {
                e.preventDefault();
                if (href && /^(https?:|mailto:)/i.test(href)) void openUrl(href);
              }}
            >
              {children}
            </a>
          );
        },
        input: (p) => <input type="checkbox" checked={!!p.checked} readOnly tabIndex={-1} />,
      }}
    >
      {props.text}
    </ReactMarkdown>
  );
});
