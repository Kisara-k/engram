// A note laid over the right side of the view, so two things can be seen at once.
import { Maximize2 } from "lucide-react";
import { useStore } from "../core/store";
import { IconButton, SidePanel } from "../design/ui";
import { PageFrame } from "../features/pages/PageFrame";

export function Peek() {
  const peek = useStore((s) => s.peek);
  const { closePeek, open } = useStore.getState();
  if (!peek) return null;
  return (
    <SidePanel
      overlay
      title={peek.path.replace(/^.*\//, "").replace(/\.md$/i, "")}
      onClose={() => void closePeek()}
      actions={
        <IconButton
          tiny
          label="Open as page"
          icon={<Maximize2 aria-hidden />}
          onClick={() => void open(peek.path)}
        />
      }
    >
      <PageFrame path={peek.path} peek />
    </SidePanel>
  );
}
