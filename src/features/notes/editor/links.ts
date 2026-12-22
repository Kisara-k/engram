// What a link target names, and following the link under the pointer with Ctrl or Cmd.
import { syntaxTree } from "@codemirror/language";
import type { EditorState, Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { parseWikilink, wikilinkAnchor } from "../../../core/markdown";

/** `@lezer/common` is not a direct dependency, so the node type is taken from the tree. */
export type SyntaxNode = ReturnType<typeof syntaxTree>["topNode"];

export interface NameEntry {
  path: string;
  name: string;
  aliases?: string[];
}

/**
 * Tells whether a target resolves, by the index's rules (path or path ending, file name, alias).
 * A board is looked up among `files`. Other files are not listed, so they count as present.
 */
export function targetResolver(
  notes: readonly NameEntry[],
  files: readonly { path: string }[] = [],
): (target: string) => boolean {
  const boards = files.map((f) => `/${f.path.toLowerCase()}`).filter((p) => p.endsWith(".canvas"));
  const names = new Set<string>();
  const paths: string[] = [];
  for (const note of notes) {
    const path = note.path.toLowerCase().replace(/\.md$/, "");
    paths.push(`/${path}`);
    names.add(path.slice(path.lastIndexOf("/") + 1));
    for (const alias of note.aliases ?? []) names.add(alias.toLowerCase());
  }
  return (target) => {
    const wanted = target
      .trim()
      .replace(/\\/g, "/")
      .replace(/^(\.?\/)+/, "")
      .toLowerCase()
      .replace(/\.md$/, "");
    if (wanted.endsWith(".canvas")) return boards.some((p) => p.endsWith(`/${wanted}`));
    if (/\.(base|pdf|png|jpe?g|gif|bmp|svg|webp|avif|mp3|wav|mp4|webm)$/.test(wanted)) return true;
    return wanted.includes("/") ? paths.some((p) => p.endsWith(`/${wanted}`)) : names.has(wanted);
  };
}

export type LinkTarget = { note: string } | { web: string };

/** The link written at `pos`, if following it leads somewhere. */
export function linkAt(state: EditorState, pos: number): LinkTarget | null {
  for (const side of [1, -1] as const) {
    let node: SyntaxNode | null = syntaxTree(state).resolveInner(pos, side);
    for (; node; node = node.parent) {
      if (node.name === "Wikilink" || node.name === "Embed") {
        const open = node.name === "Embed" ? 3 : 2;
        const link = parseWikilink(state.sliceDoc(node.from + open, node.to - 2));
        const anchor = wikilinkAnchor(link);
        // `[[#Heading]]` names a place in this note: it has no target.
        const note = anchor ? `${link.target}#${anchor}` : link.target;
        return note ? { note } : null;
      }
      const url = node.name === "Link" ? node.getChild("URL") : node.name === "URL" ? node : null;
      if (url) {
        const address = state.sliceDoc(url.from, url.to);
        if (/^(https?:|mailto:)/i.test(address)) return { web: address };
        const path = address.split("#")[0];
        return /\.md$/i.test(path) ? { note: path.slice(0, -3).replace(/%20/g, " ") } : null;
      }
    }
  }
  return null;
}

/** Ctrl or Cmd+click follows a link; resting on one with the key held previews the note. */
export function followLinks(
  follow: (link: LinkTarget) => void,
  preview?: (note: string | null, at: DOMRect) => void,
): Extension {
  let shown: string | null = null;
  return EditorView.domEventHandlers({
    mousemove(event, view) {
      if (!preview) return false;
      const held = event.ctrlKey || event.metaKey;
      const pos = held ? view.posAtCoords({ x: event.clientX, y: event.clientY }, false) : null;
      const link = pos === null ? null : linkAt(view.state, pos);
      const note = link && "note" in link ? link.note : null;
      if (note === shown) return false;
      shown = note;
      preview(note, new DOMRect(event.clientX, event.clientY - 8, 0, 16));
      return false;
    },
    mousedown(event, view) {
      if (event.button !== 0 || !(event.ctrlKey || event.metaKey)) return false;
      const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
      const link = pos === null ? null : linkAt(view.state, pos);
      if (!link) return false;
      event.preventDefault();
      follow(link);
      return true;
    },
  });
}
