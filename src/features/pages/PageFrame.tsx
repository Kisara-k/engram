// The page of one note, in the main view or in the peek.
import { NoteSurface } from "../notes/NoteSurface";

export function PageFrame(props: { path: string; peek?: boolean; missing?: Set<string> }) {
  // A new path is a new view: its own text, save queue and editor.
  return <NoteSurface key={props.path} {...props} />;
}
