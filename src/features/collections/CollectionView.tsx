// The items of one kind. The table and cards arrive with a later task; until then each shows what
// belongs there and the action that makes the first item.
import { useCallback, useState } from "react";
import { api, type CollectionSpec } from "../../core/api";
import { useStore } from "../../core/store";
import { Pending, PromptDialog } from "../../design/ui";

export type CollectionKind = "source" | "idea" | "note" | "board";

export function CollectionView(props: { spec: CollectionSpec; title: string }) {
  const { spec, title } = props;
  const [naming, setNaming] = useState(false);
  const kind = spec.kind as CollectionKind;
  const load = useCallback(() => api.collectionQuery(spec), [spec]);
  const addSource = {
    label: "Add a source",
    primary: true,
    onClick: () => void useStore.getState().go({ at: "add_source" }),
  };
  const content = {
    source: { text: "Books, articles and talks you add belong here.", action: addSource },
    idea: { text: "The insights of your sources belong here, one idea each.", action: addSource },
    note: {
      text: "Your own writing belongs here.",
      action: {
        label: "New note",
        primary: true,
        onClick: () => useStore.getState().set({ newNoteOpen: true }),
      },
    },
    board: {
      text: "Boards for thinking with cards belong here.",
      action: { label: "New board", primary: true, onClick: () => setNaming(true) },
    },
  }[kind];

  const createBoard = async (name: string) => {
    const { refresh, open, fail } = useStore.getState();
    try {
      const path = await api.itemCreate("Boards", name, "canvas");
      await refresh();
      await open(path);
    } catch (e) {
      fail(e);
    }
  };

  return (
    <div className="main single">
      <section className="panel glass" aria-label={title}>
        <header className="view-head">
          <h2 className="view-title">{title}</h2>
        </header>
        <Pending load={load} errorTitle={`${title} could not be loaded.`} action={content.action}>
          {content.text} The list is still to come; until then, find one by name with Ctrl+K.
        </Pending>
      </section>
      {naming && (
        <PromptDialog
          title="New board"
          label="Name"
          action="Create"
          onSubmit={createBoard}
          onClose={() => setNaming(false)}
        />
      )}
    </div>
  );
}
