// The start of the linked note, shown beside the link.
import { useEffect, useState } from "react";
import { api } from "../core/api";
import { Markdown } from "./Markdown";
import { hidePreview, keepPreview, usePreview } from "./linkPreview";

const SHOWN = 1200;
const WIDTH = 360;
const HEIGHT = 320;

export function LinkPreviewCard() {
  const preview = usePreview((s) => s.preview);
  const [found, setFound] = useState<{ path: string; text: string } | null>(null);

  useEffect(() => {
    setFound(null);
    if (!preview) return;
    let alive = true;
    const [name, ...rest] = preview.target.split("#");
    void (async () => {
      const path = await api.resolve(name, preview.from);
      if (!path || !/\.md$/i.test(path)) return;
      const section = await api.section(path, rest.join("#") || null, SHOWN);
      if (alive && section.found) setFound({ path, text: section.text });
    })().catch(() => {});
    const gone = () => usePreview.setState({ preview: null });
    window.addEventListener("keydown", gone);
    window.addEventListener("pointerdown", gone);
    return () => {
      alive = false;
      window.removeEventListener("keydown", gone);
      window.removeEventListener("pointerdown", gone);
    };
  }, [preview]);

  if (!preview || !found) return null;
  const below = preview.bottom + HEIGHT + 12 < window.innerHeight;
  return (
    <div
      className="link-preview menu glass"
      role="tooltip"
      style={{
        left: Math.max(8, Math.min(preview.left, window.innerWidth - WIDTH - 8)),
        ...(below ? { top: preview.bottom + 4 } : { bottom: window.innerHeight - preview.top + 4 }),
      }}
      onPointerEnter={keepPreview}
      onPointerLeave={() => hidePreview()}
      onPointerDown={(e) => e.stopPropagation()}
    >
      <div className="reader compact">
        <Markdown text={found.text} from={found.path} embedded />
      </div>
    </div>
  );
}
