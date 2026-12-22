// Note text as it is read: everything Engram writes and Obsidian knows, formatted. Raw HTML in
// notes is not run.
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Bug,
  Check,
  CircleCheckBig,
  CircleHelp,
  ClipboardList,
  Flame,
  Info,
  List,
  Pencil,
  Quote,
  TriangleAlert,
  X,
  Zap,
} from "lucide-react";
import {
  createContext,
  type HTMLAttributes,
  memo,
  type ReactNode,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";
import ReactMarkdown, { type Components, defaultUrlTransform } from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import { api } from "../core/api";
import {
  type CalloutType,
  isImageTarget,
  md,
  parseWikilink,
  splitImageAlt,
  wikilinkAnchor,
  wikilinkLabel,
} from "../core/markdown";
import { useStore } from "../core/store";
import { CodeBlock } from "./CodeBlock";
import { hidePreview, showPreview } from "./linkPreview";
import { type MdNode, prepareSource, transform } from "./markdownTree";
import { Formula } from "./Math";
import { Picture } from "./Picture";

const ICONS: Record<CalloutType, typeof Info> = {
  note: Pencil,
  abstract: ClipboardList,
  info: Info,
  todo: CircleCheckBig,
  tip: Flame,
  success: Check,
  question: CircleHelp,
  warning: TriangleAlert,
  failure: X,
  danger: Zap,
  bug: Bug,
  example: List,
  quote: Quote,
};

/** A note's text as far as an embed shows it. */
const EMBED_LIMIT = 100_000;

interface Reading {
  from: string;
  missing?: Set<string>;
  onToggle?: (line: number) => void;
  /** The notes this text is embedded in, so that an embed cannot repeat itself. */
  seen: string[];
}

const Context = createContext<Reading>({ from: "", seen: [] });
const TaskLine = createContext<number | null>(null);

function WikiLink(props: { inner: string }) {
  const { from, missing } = useContext(Context);
  const link = parseWikilink(props.inner);
  const anchor = wikilinkAnchor(link);
  const target = anchor ? `${link.target}#${anchor}` : link.target;
  const gone = link.target !== "" && missing?.has(link.target.toLowerCase());
  return (
    <a
      href="#"
      className={gone ? `${md.wikilink} ${md.unresolved}` : md.wikilink}
      title={gone ? `${link.target} does not exist yet. Click to create it.` : undefined}
      onClick={(e) => {
        e.preventDefault();
        hidePreview(0);
        void useStore.getState().openTarget(target, from);
      }}
      onPointerEnter={(e) => !gone && showPreview(target, from, e.currentTarget.getBoundingClientRect())}
      onPointerLeave={() => hidePreview()}
    >
      {wikilinkLabel(link)}
    </a>
  );
}

function Embed(props: { inner: string }) {
  const outer = useContext(Context);
  const link = useMemo(() => parseWikilink(props.inner), [props.inner]);
  const anchor = wikilinkAnchor(link);
  const picture = isImageTarget(link.target);
  const [found, setFound] = useState<{ path: string; text: string } | string | null>(null);
  const revision = useStore((s) => s.revision);
  const named = [link.target, anchor].filter(Boolean).join("#");

  useEffect(() => {
    if (picture) return;
    let alive = true;
    void (async () => {
      const path = await api.resolve(link.target, outer.from);
      if (!path) return `${link.target} does not exist yet.`;
      if (!/\.md$/i.test(path)) return `${link.target} is not a note.`;
      if (outer.seen.includes(`${path}#${anchor ?? ""}`)) return `${named} is already shown above.`;
      const section = await api.section(path, anchor, EMBED_LIMIT);
      return section.found ? { path, text: section.text } : `${named} does not exist.`;
    })().then(
      (result) => alive && setFound(result),
      () => alive && setFound(`${named} could not be read.`),
    );
    return () => {
      alive = false;
    };
  }, [picture, link.target, anchor, named, outer.from, outer.seen, revision]);

  if (picture) return <Picture src={link.target} from={outer.from} alt={link.target} size={link.size} />;
  if (found === null) return null;
  if (typeof found === "string") return <span className={md.embedNotice}>{found}</span>;
  return (
    <span className={`${md.embed} embed-note`}>
      <button
        type="button"
        className="quiet-button small embed-name"
        onClick={() => void useStore.getState().openTarget(named, outer.from)}
      >
        {wikilinkLabel({ ...link, alias: null })}
      </button>
      <Markdown
        text={found.text}
        from={found.path}
        seen={[...outer.seen, `${found.path}#${anchor ?? ""}`]}
        embedded
      />
    </span>
  );
}

function Task(props: { checked: boolean }) {
  const { onToggle } = useContext(Context);
  const line = useContext(TaskLine);
  const enabled = onToggle !== undefined && line !== null;
  return (
    <input
      type="checkbox"
      className={md.task}
      checked={props.checked}
      aria-label={props.checked ? "Done task" : "Open task"}
      disabled={!enabled}
      onChange={() => enabled && onToggle(line)}
    />
  );
}

type Element = HTMLAttributes<HTMLElement> & { node?: unknown } & Record<string, unknown>;

/** The props of an element without the tree node react-markdown passes along. */
function plainProps(props: object): Element {
  const rest = { ...props } as Element;
  delete rest.node;
  return rest;
}

function Anchor(props: { href?: string; children?: ReactNode }) {
  const { href, children } = props;
  const from = useContext(Context).from;
  if (href?.startsWith("#wikilink/")) return <WikiLink inner={decodeURIComponent(href.slice(10))} />;
  if (href?.startsWith("#tag/")) {
    const tag = decodeURIComponent(href.slice(5));
    return (
      <a
        href="#"
        className={md.tag}
        onClick={(e) => {
          e.preventDefault();
          void useStore.getState().go({ at: "topic", topic: tag });
        }}
      >
        {children}
      </a>
    );
  }
  // A footnote and its way back stay inside the text they belong to.
  const inside = href?.startsWith("#") ? href.slice(1) : null;
  return (
    <a
      href={href}
      className={inside ? md.footnoteRef : md.link}
      onClick={(e) => {
        e.preventDefault();
        if (inside)
          e.currentTarget
            .closest(".md-read")
            ?.querySelector(`[id="${inside}"]`)
            ?.scrollIntoView({ block: "center" });
        else if (href && /^(https?:|mailto:)/i.test(href)) void openUrl(href);
        else if (href) void useStore.getState().openTarget(decodeURI(href).replace(/\.md(?=#|$)/i, ""), from);
      }}
    >
      {children}
    </a>
  );
}

function Image(props: { src: string; alt: string }) {
  const from = useContext(Context).from;
  const shown = splitImageAlt(props.alt);
  return <Picture src={props.src} from={from} alt={shown.alt} size={shown.size} />;
}

const components: Components = {
  a: ({ href, children }) => <Anchor href={href}>{children}</Anchor>,
  img: ({ src, alt }) => <Image src={String(src ?? "")} alt={alt ?? ""} />,
  span(props) {
    const { children, ...rest } = plainProps(props);
    const embed = rest["data-embed"];
    if (typeof embed === "string") return <Embed inner={embed} />;
    const icon = rest["data-icon"];
    if (typeof icon === "string") {
      const Icon = ICONS[icon as CalloutType] ?? Pencil;
      return (
        <span className={md.calloutIcon}>
          <Icon aria-hidden />
        </span>
      );
    }
    return <span {...rest}>{children as ReactNode}</span>;
  },
  input: (props) => <Task checked={!!props.checked} />,
  li(props) {
    const { children, ...rest } = plainProps(props);
    const line = Number(rest["data-line"]) || null;
    return (
      <li {...rest}>
        <TaskLine.Provider value={line}>{children as ReactNode}</TaskLine.Provider>
      </li>
    );
  },
  pre(props) {
    const code = (props.node?.children[0] ?? null) as null | {
      properties?: { className?: unknown };
      children?: { value?: string }[];
    };
    const classes = Array.isArray(code?.properties?.className) ? code.properties.className.map(String) : [];
    const text = (code?.children?.map((c) => c.value ?? "").join("") ?? "").replace(/\n$/, "");
    const line =
      Number((code?.properties as Record<string, unknown> | undefined)?.["data-line"]) || undefined;
    if (classes.includes("math-display")) return <Formula tex={text} display />;
    const language = classes.find((c) => c.startsWith("language-"))?.slice(9) ?? "";
    return <CodeBlock code={text} language={language} line={line} />;
  },
  code(props) {
    const { className, children } = props;
    if (className?.includes("math-inline")) return <Formula tex={String(children)} display={false} />;
    if (className?.includes("math-display")) return <Formula tex={String(children)} display />;
    return <code className={md.code}>{children}</code>;
  },
  table(props) {
    const { children, ...rest } = plainProps(props);
    return (
      <table {...rest} className={md.table}>
        {children as ReactNode}
      </table>
    );
  },
};

export const Markdown = memo(function Markdown(props: {
  text: string;
  /** The note the text belongs to; links resolve as seen from it. */
  from: string;
  /** Lowercased targets known not to exist, shown differently. */
  missing?: Set<string>;
  /** Lines before the text in its file, so that blocks carry their file line. */
  lineOffset?: number;
  /** Ticks or unticks the task on a file line; without it the boxes only show. */
  onToggle?: (line: number) => void;
  seen?: string[];
  /** Inside another text: footnote ids and line numbers are its own. */
  embedded?: boolean;
}) {
  const { text, from, missing, lineOffset = 0, onToggle, seen, embedded } = props;
  const context = useMemo(
    () => ({ from, missing, onToggle, seen: seen ?? [] }),
    [from, missing, onToggle, seen],
  );
  const source = useMemo(() => prepareSource(text), [text]);
  const plugins = useMemo(
    () => [remarkGfm, remarkMath, () => (tree: MdNode) => transform(tree, lineOffset)],
    [lineOffset],
  );
  return (
    <Context.Provider value={context}>
      <div className={embedded ? "md-read embedded" : "md-read"}>
        <ReactMarkdown
          remarkPlugins={plugins}
          components={components}
          urlTransform={(url) => (url.startsWith("data:image/") ? url : defaultUrlTransform(url))}
        >
          {source}
        </ReactMarkdown>
      </div>
    </Context.Provider>
  );
});
