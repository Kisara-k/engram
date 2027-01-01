// At the top of an idea: the one that replaced it, and those it replaced.
import { api, type PageContext, type Replacement } from "../../core/api";
import { useStore } from "../../core/store";
import { Chip } from "../../design/ui";
import { undoing } from "../history/undo";
import { written } from "./connect";
import { toast } from "../../theme-kit/ui/toast";

function when(on: string | null): string {
  if (!on) return "";
  const [y, m, d] = on.split("-").map(Number);
  return ` on ${new Date(y, m - 1, d).toLocaleDateString(undefined, { dateStyle: "medium" })}`;
}

const link = (item: Replacement) => (
  <Chip key={item.path} kind={item.kind} onClick={() => void useStore.getState().open(item.path)}>
    {item.name}
  </Chip>
);

export function Replaced(props: { page: PageContext }) {
  const { item, superseded, replaces = [] } = props.page;
  const restore = async () => {
    const id = await written(() => api.ideaSupersede(item.path, null));
    if (id !== null) toast(`"${item.name}" stands again.`, "success", { undo: undoing(id) });
  };
  return (
    <>
      {superseded && (
        <div className="replaced" role="note">
          <span>Replaced{when(superseded.on)} by</span>
          {link(superseded)}
          <button type="button" className="btn ghost small" onClick={() => void restore()}>
            It still stands
          </button>
        </div>
      )}
      {replaces.length > 0 && (
        <div className="replaced">
          <span className="page-faint">Replaces</span>
          {replaces.map((old) => (
            <span key={old.path} title={old.on ? `Replaced${when(old.on)}` : undefined}>
              {link(old)}
            </span>
          ))}
        </div>
      )}
    </>
  );
}
