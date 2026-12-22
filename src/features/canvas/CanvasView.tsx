// Placeholder root of M5: a later task fills it and mounts it.
import { Frame } from "lucide-react";
import { Empty } from "../../design/ui";

export function CanvasView() {
  return <Empty icon={<Frame aria-hidden />} title="No cards on this canvas yet" />;
}
