/** The shortcut a key press makes, as the settings write it: Ctrl, Alt or the Windows key with a
 * letter, a digit or a function key. Null while only such keys are held, or for any other key. */
export function keysOf(e: {
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}): string | null {
  const main = /^(?:Key([A-Z])|Digit(\d)|(F\d{1,2}))$/.exec(e.code);
  if (!main || !(e.ctrlKey || e.altKey || e.metaKey)) return null;
  return [
    e.ctrlKey && "Ctrl",
    e.altKey && "Alt",
    e.shiftKey && "Shift",
    e.metaKey && "Win",
    main[1] ?? main[2] ?? main[3],
  ]
    .filter(Boolean)
    .join("+");
}
