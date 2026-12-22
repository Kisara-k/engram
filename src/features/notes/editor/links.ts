// What a link target names, and following the link under the pointer with Ctrl or Cmd.
import { syntaxTree } from "@codemirror/language";
import type { EditorState, Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { parseWikilink } from "../../../core/markdown";

/** `@lezer/common` is not a direct dependency, so the node type is taken from the tree. */
export type SyntaxNode = ReturnType<typeof syntaxTree>["topNode"];

export interface NameEntry {
  path: string;
  name: string;
  aliases?: string[];
}

/**
 * Tells whether a target resolves, by the index's rules (path or path ending, file name, alias).
 * Files that are not notes are not listed, so a target with their extension counts as present.
 */
export function targetResolver(notes: readonly NameEntry[]): (target: string) => boolean {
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
    if (/\.(canvas|base|pdf|png|jpe?g|gif|bmp|svg|webp|avif|mp3|wav|mp4|webm)$/.test(wanted)) return true;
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
        const { target } = parseWikilink(state.sliceDoc(node.from + open, node.to - 2));
        return target ? { note: target } : null;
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

export function followLinks(follow: (link: LinkTarget) => void): Extension {
  return EditorView.domEventHandlers({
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
