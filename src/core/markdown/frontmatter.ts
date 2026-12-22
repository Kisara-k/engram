/**
 * Length of the YAML block at the start of a note, up to and including the newline after its closing
 * fence. 0 when there is none. A leading byte order mark counts as part of the block.
 */
export function frontmatterLength(src: string): number {
  const open = /^\uFEFF?---[ \t]*\r?\n/.exec(src);
  if (!open) return 0;
  const close = /^(?:---|\.\.\.)[ \t]*(?:\r?\n|$)/gm;
  close.lastIndex = open[0].length;
  const found = close.exec(src);
  return found ? found.index + found[0].length : 0;
}
