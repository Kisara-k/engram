/**
 * The end (exclusive) of the math span opening at `text[at]`, or null. `$…$` may not have a space
 * inside its dollars, and its closing dollar may not be followed by a digit, so prices are not math.
 */
export function mathSpanEnd(text: string, at: number): number | null {
  if (text[at] !== "$") return null;
  const marks = text[at + 1] === "$" ? 2 : 1;
  const first = text[at + marks];
  if (first === undefined || (marks === 1 && /\s/.test(first))) return null;
  for (let i = at + marks; i < text.length; i++) {
    if (text[i] === "\\") {
      i++;
    } else if (text[i] === "$") {
      if (i === at + marks) return null;
      if (marks === 2) {
        if (text[i + 1] === "$") return i + 2;
      } else {
        return /\s/.test(text[i - 1]) || /[\d$]/.test(text[i + 1] ?? "") ? null : i + 1;
      }
    }
  }
  return null;
}
