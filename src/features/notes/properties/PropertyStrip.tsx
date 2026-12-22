// Placeholder root of M5: a later task fills it and mounts it.
import { List } from "lucide-react";
import { Empty } from "../../../design/ui";

export function PropertyStrip() {
  return <Empty icon={<List aria-hidden />} title="No properties yet" />;
}
