// Colour groups by topic or kind, saved in the settings.
import { X } from "lucide-react";
import { api, type GraphGroup } from "../../core/api";
import { useNoteKinds } from "../../core/kinds";
import { kindLabel, useStore } from "../../core/store";
import { IconButton } from "../../design/ui";
import { SavedColorMenu } from "../../theme-kit/ui/ColorPicker";
import { Combobox } from "../../theme-kit/ui/Combobox";
import { useAppearance } from "../../theme-kit/ui/useAppearance";
import { toast } from "../../theme-kit/ui/toast";
import { undoWith } from "../history/undo";

async function save(groups: GraphGroup[]) {
  try {
    const info = await api.settingsSet({ graph_groups: groups });
    useStore.getState().set({ info });
    return true;
  } catch (e) {
    useStore.getState().fail(e);
    return false;
  }
}

export function Groups({ topics }: { topics: string[] }) {
  const groups = useStore((s) => s.info?.settings.graph_groups) ?? [];
  const kinds = useNoteKinds();
  const accent = useAppearance().state?.settings.accent;
  const nameOf = (g: GraphGroup) => (g.kind === "tag" ? `#${g.value}` : kindLabel(g.value));
  const add = (chosen: string) => {
    const [kind, value] = chosen.split(":") as [GraphGroup["kind"], string];
    if (value && accent) void save([...groups, { kind, value, color: accent }]);
  };
  const remove = async (group: GraphGroup, at: number) => {
    const same = (g: GraphGroup) => g.kind === group.kind && g.value === group.value;
    if (!(await save(groups.filter((g) => !same(g))))) return;
    toast(`Colour group ${nameOf(group)} removed`, "success", {
      undo: undoWith(async () => {
        const now = useStore.getState().info?.settings.graph_groups ?? [];
        return now.some(same) || save([...now.slice(0, at), group, ...now.slice(at)]);
      }),
    });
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
          <span className="grow truncate">{nameOf(group)}</span>
          <IconButton
            tiny
            label={`Remove the group ${nameOf(group)}`}
            icon={<X aria-hidden />}
            onClick={() => void remove(group, i)}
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
            ...kinds.map((kind) => ({ value: `type:${kind}`, label: kindLabel(kind) })),
          ]}
        />
      </div>
    </div>
  );
}
