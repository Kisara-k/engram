// The page of one note, in the main view or in the peek. Until the pages of each kind exist it is
// the note view itself.
import { NoteView } from "../notes/NoteView";

export function PageFrame(props: { path: string; peek?: boolean; missing?: Set<string> }) {
  // A new path is a new view: its own text, save queue and editor.
  return <NoteView key={props.path} {...props} />;
}
