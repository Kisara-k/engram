// A cell's value as it is read: dates in words, topics as pills, a linked note as its chip.
import { Check } from "lucide-react";
import type { PropValue } from "../../../core/api";
import { useStore } from "../../../core/store";
import { Chip, Pill } from "../../../design/ui";

const date = new Intl.DateTimeFormat(undefined, { year: "numeric", month: "short", day: "numeric" });

export function formatDate(text: string): string {
  const day = /^(\d{4})-(\d{2})-(\d{2})/.exec(text);
  return day ? date.format(new Date(Number(day[1]), Number(day[2]) - 1, Number(day[3]))) : text;
}

const LINK = /^\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|([^\]]+))?\]\]$/;

function Text({ text }: { text: string }) {
  const link = LINK.exec(text.trim());
  if (!link) return <>{text}</>;
  return <Chip onClick={() => void useStore.getState().openTarget(link[1], "")}>{link[2] ?? link[1]}</Chip>;
}

export function Value({ column, value }: { column: string; value: PropValue | null }) {
  if (value === null) return null;
  if (column === "importance")
    return <>{value.value === "high" ? "High" : value.value === "low" ? "Low" : String(value.value)}</>;
  // Only what is there is said: a column of "No" and "0" would be noise.
  if (column === "independent_sources")
    return value.value ? <>{value.value === 1 ? "1 source" : `${String(value.value)} sources`}</> : null;
  if (column === "in_my_words" && !value.value) return null;
  if (value.type === "checkbox")
    return value.value ? <Check aria-label="Yes" /> : <span aria-label="No">No</span>;
  if (value.type === "date" || value.type === "datetime") return <>{formatDate(value.value)}</>;
  if (value.type === "tags")
    return (
      <span className="row">
        {value.value.map((tag) => (
          <Pill key={tag} onClick={() => void useStore.getState().go({ at: "topic", topic: tag })}>
            #{tag}
          </Pill>
        ))}
      </span>
    );
  if (value.type === "list")
    return (
      <span className="row">
        {value.value.map((item) => (
          <Text key={item} text={item} />
        ))}
      </span>
    );
  return <Text text={String(value.value)} />;
}
