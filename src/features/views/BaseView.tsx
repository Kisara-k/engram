// Placeholder root of M5: a later task fills it and mounts it.
import { Table } from "lucide-react";
import { Empty } from "../../design/ui";

export function BaseView() {
  return <Empty icon={<Table aria-hidden />} title="No notes in this view yet" />;
}
