import { Annotation } from "@codemirror/state";

// The editor's text against the file's text: line endings and a byte order mark are kept, and a new
// version of the file is applied as the smallest set of changes.

/** What `toEditorText` took off, to put back on the way out. */
export interface FileShape {
  bom: boolean;
  crlf: boolean;
}

/** The editor holds "\n" lines without a byte order mark. */
export function toEditorText(text: string): { doc: string; shape: FileShape } {
  const bom = text.charCodeAt(0) === 0xfeff;
  const crlf = text.includes("\r\n");
  return { doc: (bom ? text.slice(1) : text).replace(/\r\n?/g, "\n"), shape: { bom, crlf } };
}

export function toFileText(doc: string, shape: FileShape): string {
  return (shape.bom ? "\uFEFF" : "") + (shape.crlf ? doc.replace(/\n/g, "\r\n") : doc);
}

export interface Change {
  from: number;
  to: number;
  insert: string;
}

/** Past this many differing lines the middle of a document is replaced in one piece. */
const MOST_EDITS = 600;

/** Runs of lines that differ, as [from, to) in `a` and in `b` (Myers' O(ND) difference). */
function hunks(a: string[], b: string[]): [number, number, number, number][] {
  const whole: [number, number, number, number][] = [[0, a.length, 0, b.length]];
  const max = Math.min(a.length + b.length, MOST_EDITS);
  const trace: Int32Array[] = [];
  const v = new Int32Array(2 * max + 3);
  const mid = max + 1;
  for (let d = 0; d <= max; d++) {
    trace.push(v.slice());
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && v[mid + k - 1] < v[mid + k + 1]) ? v[mid + k + 1] : v[mid + k - 1] + 1;
      let y = x - k;
      while (x < a.length && y < b.length && a[x] === b[y]) {
        x++;
        y++;
      }
      v[mid + k] = x;
      if (x >= a.length && y >= b.length) return backtrack(trace, a.length, b.length, mid);
    }
  }
  return whole;
}

function backtrack(trace: Int32Array[], n: number, m: number, mid: number) {
  const out: [number, number, number, number][] = [];
  let x = n;
  let y = m;
  for (let d = trace.length - 1; d > 0; d--) {
    const v = trace[d];
    const k = x - y;
    const down = k === -d || (k !== d && v[mid + k - 1] < v[mid + k + 1]);
    const px = down ? v[mid + k + 1] : v[mid + k - 1];
    const py = px - (down ? k + 1 : k - 1);
    // The one line this step removed or added, before the run of equal lines that followed it.
    const [fx, fy] = [px, py];
    const [tx, ty] = down ? [px, py + 1] : [px + 1, py];
    const next = out[out.length - 1];
    if (next && next[0] === tx && next[2] === ty) {
      next[0] = fx;
      next[2] = fy;
    } else {
      out.push([fx, tx, fy, ty]);
    }
    x = px;
    y = py;
  }
  return out.reverse();
}

/** The changes that turn `before` into `after`: by line, each narrowed to the characters that differ. */
export function changesBetween(before: string, after: string): Change[] {
  if (before === after) return [];
  const a = before.split(/(?<=\n)/);
  const b = after.split(/(?<=\n)/);
  const starts = [0];
  for (const line of a) starts.push(starts[starts.length - 1] + line.length);
  return hunks(a, b).map(([af, at, bf, bt]) => {
    let from = starts[af];
    const old = before.slice(from, starts[at]);
    let insert = b.slice(bf, bt).join("");
    let head = 0;
    while (head < old.length && head < insert.length && old[head] === insert[head]) head++;
    let tail = 0;
    while (
      tail < old.length - head &&
      tail < insert.length - head &&
      old[old.length - 1 - tail] === insert[insert.length - 1 - tail]
    )
      tail++;
    from += head;
    insert = insert.slice(head, insert.length - tail);
    return { from, to: from + old.length - head - tail, insert };
  });
}

/** Marks a change that came from outside the editor. */
export const external = Annotation.define<boolean>();
