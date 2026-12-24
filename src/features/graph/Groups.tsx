// Colour groups by topic or kind, saved in the settings.
import { X } from "lucide-react";
import { api, type GraphGroup } from "../../core/api";
import { KIND_LABEL, useStore } from "../../core/store";
import { IconButton } from "../../design/ui";
import { SavedColorMenu } from "../../theme-kit/ui/ColorPicker";
import { Combobox } from "../../theme-kit/ui/Combobox";
import { useAppearance } from "../../theme-kit/ui/useAppearance";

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
  const accent = useAppearance().state?.settings.accent;
  const nameOf = (g: GraphGroup) => (g.kind === "tag" ? `#${g.value}` : (KIND_LABEL[g.value] ?? g.value));
  const add = (chosen: string) => {
    const [kind, value] = chosen.split(":") as [GraphGroup["kind"], string];
    if (value && accent) void save([...groups, { kind, value, color: accent }]);
  };
  return (
    <div className="group-list" role="group" aria-label="Colour groups">
      <span className="section-label">Colour groups</span>
      {groups.map((group, i) => (
        <div key={`${group.kind}:${group.value}`} className="group-item">
          <SavedColorMenu
            label={`Colour of ${nameOf(group)}`}
            seed={group.color}
            selection={group.color}
            onSelect={(color) => void save(groups.map((g, j) => (j === i ? { ...g, color } : g)))}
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
      <div className="field">
        <span>Add a group</span>
        <Combobox
          aria-label="Add a group"
          value=""
          onChange={add}
          options={[
            { value: "", label: "Choose a topic or a kind" },
            ...topics.map((tag) => ({ value: `tag:${tag}`, label: `#${tag}` })),
            ...KINDS.map((kind) => ({ value: `type:${kind}`, label: KIND_LABEL[kind] })),
          ]}
        />
      </div>
    </div>
  );
}
