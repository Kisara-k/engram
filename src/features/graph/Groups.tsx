// Colour groups by topic or kind, saved in the settings.
import { X } from "lucide-react";
import { api, type GraphGroup } from "../../core/api";
import { KIND_LABEL, useStore } from "../../core/store";
import { IconButton } from "../../design/ui";

const KINDS = ["idea", "source", "concept", "question", "journal", "note"];

async function save(groups: GraphGroup[]) {
  try {
    const info = await api.settingsSet({ graph_groups: groups });
    useStore.getState().set({ info });
  } catch (e) {
    useStore.getState().fail(e);
  }
}

export function Groups({ topics }: { topics: string[] }) {
  const groups = useStore((s) => s.info?.settings.graph_groups) ?? [];
  const accent = useStore((s) => s.info?.settings.appearance.accent) ?? "";
  const nameOf = (g: GraphGroup) => (g.kind === "tag" ? `#${g.value}` : (KIND_LABEL[g.value] ?? g.value));
  const add = (chosen: string) => {
    const [kind, value] = chosen.split(":") as [GraphGroup["kind"], string];
    if (value) void save([...groups, { kind, value, color: accent }]);
  };
  return (
    <div className="group-list" role="group" aria-label="Colour groups">
      <span className="section-label">Colour groups</span>
      {groups.map((group, i) => (
        <div key={`${group.kind}:${group.value}`} className="group-item">
          <input
            type="color"
            aria-label={`Colour of ${nameOf(group)}`}
            value={group.color}
            onChange={(e) => void save(groups.map((g, j) => (j === i ? { ...g, color: e.target.value } : g)))}
          />
          <span className="grow ellipsis">{nameOf(group)}</span>
          <IconButton
            tiny
            label={`Remove the group ${nameOf(group)}`}
            icon={<X aria-hidden />}
            onClick={() => void save(groups.filter((_, j) => j !== i))}
          />
        </div>
      ))}
      <label className="field">
        Add a group
        <select value="" onChange={(e) => add(e.target.value)}>
          <option value="">Choose a topic or a kind</option>
          {topics.map((tag) => (
            <option key={tag} value={`tag:${tag}`}>
              #{tag}
            </option>
          ))}
          {KINDS.map((kind) => (
            <option key={kind} value={`type:${kind}`}>
              {KIND_LABEL[kind]}
            </option>
          ))}
        </select>
      </label>
    </div>
  );
}
