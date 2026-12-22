// The shared Models page (providers, presets, tasks), wired to this app's one command.
import { ModelsPage, type Call } from "../../agent-kit/models";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import "./models.css";

/** Commands after which a task may have gained or lost its model. */
const CHANGES = new Set(["set_key", "set_provider", "save_preset", "delete_preset", "set_task", "undo"]);

const call: Call = async (cmd, args) => {
  try {
    return await api.modelsUi(cmd, args);
  } finally {
    if (CHANGES.has(cmd)) {
      const { setInfo, fail } = useStore.getState();
      void api.start().then(setInfo).catch(fail);
    }
  }
};

export function ModelsPanel() {
  return (
    <div className="models-panel">
      <ModelsPage call={call} app="engram" />
    </div>
  );
}
