// Placeholder root of M5: a later task fills it and mounts it.
import { Tags } from "lucide-react";
import { Empty } from "../../design/ui";

export function TagsPane() {
  return <Empty icon={<Tags aria-hidden />} title="No tags yet" />;
}
