// Left panel: search, type and tag filters, the folder tree, and note and folder actions.
import { CalendarDays, ChevronRight, FolderPlus, Plus, Search, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, type NoteMeta, type SearchHit } from "../../core/api";
import { useStore } from "../../core/store";
import { ConfirmDialog, Dialog, Highlight, KindDot, PromptDialog } from "../../design/ui";

const KINDS: [string, string][] = [
  ["all", "All"],
  ["idea", "Ideas"],
  ["source", "Sources"],
  ["concept", "Concepts"],
  ["journal", "Journal"],
];
const TEMPLATE_FOLDER: Record<string, string> = {
  idea: "Ideas",
  source: "Sources",
  concept: "Concepts",
  note: "",
};

interface TreeNode {
  path: string;
  name: string;
  children: TreeNode[];
  notes: NoteMeta[];
}

function buildTree(folders: string[], notes: NoteMeta[]): TreeNode {
  const root: TreeNode = { path: "", name: "", children: [], notes: [] };
  const byPath = new Map<string, TreeNode>([["", root]]);
  const ensure = (path: string): TreeNode => {
    const found = byPath.get(path);
    if (found) return found;
    const cut = path.lastIndexOf("/");
    const node: TreeNode = { path, name: path.slice(cut + 1), children: [], notes: [] };
    ensure(cut < 0 ? "" : path.slice(0, cut)).children.push(node);
    byPath.set(path, node);
    return node;
  };
  [...folders].sort((a, b) => a.localeCompare(b)).forEach(ensure);
  for (const note of notes) ensure(note.folder).notes.push(note);
  for (const node of byPath.values())
    node.notes.sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));
  return root;
}

type Menu = { x: number; y: number; note?: NoteMeta; folder?: string };
type Ask =
  | { type: "new"; folder: string }
  | { type: "folder"; parent: string }
  | { type: "move"; note: NoteMeta }
  | { type: "rename-folder"; folder: string }
  | { type: "delete"; note: NoteMeta };

export function Sidebar() {
  const listing = useStore((s) => s.listing);
  const current = useStore((s) => s.current);
  const tagFilter = useStore((s) => s.tagFilter);
  const vault = useStore((s) => s.info?.vault);
  const { open, refresh, createNote, fail, toast, set } = useStore.getState();

  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [kind, setKind] = useState("all");
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [menu, setMenu] = useState<Menu | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);

  useEffect(() => {
    if (!query.trim()) return setHits(null);
    const timer = window.setTimeout(() => {
      api.search(query, 40).then(setHits).catch(fail);
    }, 140);
    return () => window.clearTimeout(timer);
  }, [query, listing, fail]);

  // The open note's folders are expanded so it is visible in the tree.
  useEffect(() => {
    if (!current) return;
    const parts = current.split("/").slice(0, -1);
    if (parts.length === 0) return;
    setExpanded((old) => {
      const next = new Set(old);
      parts.forEach((_, i) => next.add(parts.slice(0, i + 1).join("/")));
      return next.size === old.size ? old : next;
    });
  }, [current]);

  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    window.addEventListener("click", close);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("keydown", close);
    };
  }, [menu]);

  const tree = useMemo(() => buildTree(listing.folders, listing.notes), [listing]);
  const filtered = useMemo(() => {
    if (kind === "all" && !tagFilter) return null;
    return listing.notes
      .filter((n) => (kind === "all" || n.kind === kind) && (!tagFilter || n.tags.includes(tagFilter)))
      .sort((a, b) => b.mtime - a.mtime);
  }, [listing, kind, tagFilter]);

  const toggle = (path: string) =>
    setExpanded((old) => {
      const next = new Set(old);
      if (!next.delete(path)) next.add(path);
      return next;
    });

  const noteRow = (note: NoteMeta, depth: number) => (
    <button
      key={note.path}
      type="button"
      className="tree-row"
      style={{ paddingLeft: 8 + depth * 14 }}
      aria-current={note.path === current}
      title={note.path}
      onClick={() => open(note.path)}
      onContextMenu={(e) => {
        e.preventDefault();
        setMenu({ x: e.clientX, y: e.clientY, note });
      }}
    >
      <KindDot kind={note.kind} />
      <span className="name">{note.name}</span>
    </button>
  );

  const folderRows = (node: TreeNode, depth: number): React.ReactNode[] =>
    node.children.flatMap((child) => {
      const isOpen = expanded.has(child.path);
      const total = child.notes.length + child.children.length;
      return [
        <button
          key={`f:${child.path}`}
          type="button"
          className="tree-row folder"
          style={{ paddingLeft: 6 + depth * 14 }}
          aria-expanded={isOpen}
          onClick={() => toggle(child.path)}
          onContextMenu={(e) => {
            e.preventDefault();
            setMenu({ x: e.clientX, y: e.clientY, folder: child.path });
          }}
        >
          <ChevronRight className="chevron" aria-hidden />
          <span className="name">{child.name}</span>
          <span className="count">{total || ""}</span>
        </button>,
        ...(isOpen
          ? [...folderRows(child, depth + 1), ...child.notes.map((n) => noteRow(n, depth + 1))]
          : []),
      ];
    });

  const act = async (work: () => Promise<unknown>, done?: string) => {
    try {
      await useStore.getState().flush?.();
      await work();
      await refresh();
      if (done) toast(done, "ok");
    } catch (e) {
      fail(e);
    }
  };

  return (
    <aside className="panel glass" aria-label="Notes">
      <div className="panel-head">
        <span className="panel-title ellipsis" title={vault?.root}>
          {vault?.name}
        </span>
        <button
          type="button"
          className="icon-button"
          aria-label="New note"
          title="New note (Ctrl+N)"
          onClick={() => setAsk({ type: "new", folder: "" })}
        >
          <Plus aria-hidden />
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label="Today's note"
          title="Today's journal note (Ctrl+D)"
          onClick={() => void act(async () => open(await api.daily()))}
        >
          <CalendarDays aria-hidden />
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label="New folder"
          title="New folder"
          onClick={() => setAsk({ type: "folder", parent: "" })}
        >
          <FolderPlus aria-hidden />
        </button>
      </div>
      <div className="sidebar-search">
        <Search aria-hidden />
        <input
          className="input"
          placeholder="Search notes"
          aria-label="Search notes"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") setQuery("");
            if (e.key === "Enter" && hits?.[0]) open(hits[0].path);
          }}
        />
      </div>
      {hits === null && (
        <div className="filters" role="group" aria-label="Note type">
          {KINDS.map(([value, label]) => (
            <button
              key={value}
              type="button"
              className="chip"
              aria-pressed={kind === value}
              onClick={() => setKind(value)}
            >
              {label}
            </button>
          ))}
          {tagFilter && (
            <button
              type="button"
              className="chip"
              aria-pressed="true"
              title="Clear the tag filter"
              onClick={() => set({ tagFilter: null })}
            >
              #{tagFilter} <X aria-hidden />
            </button>
          )}
        </div>
      )}
      <div className="panel-body">
        {hits !== null ? (
          hits.length === 0 ? (
            <p className="hint" style={{ padding: "8px 6px" }}>
              Nothing matches "{query}".
            </p>
          ) : (
            hits.map((hit) => (
              <button key={hit.path} type="button" className="hit" onClick={() => open(hit.path)}>
                <span className="hit-title">
                  <KindDot kind={hit.kind} />
                  <span className="ellipsis">{hit.name}</span>
                </span>
                <span className="hit-snippet">
                  <Highlight snippet={hit.snippet} />
                </span>
              </button>
            ))
          )
        ) : filtered !== null ? (
          filtered.length === 0 ? (
            <p className="hint" style={{ padding: "8px 6px" }}>
              No notes of this kind yet.
            </p>
          ) : (
            <div className="tree">{filtered.map((n) => noteRow(n, 0))}</div>
          )
        ) : (
          <>
            <div className="tree">
              {folderRows(tree, 0)}
              {tree.notes.map((n) => noteRow(n, 0))}
            </div>
            {listing.tags.length > 0 && (
              <>
                <div className="section-label">
                  Tags <span className="count">{listing.tags.length}</span>
                </div>
                <div className="tag-cloud">
                  {listing.tags.slice(0, 40).map((tg) => (
                    <button
                      key={tg.tag}
                      type="button"
                      className="chip"
                      onClick={() => set({ tagFilter: tg.tag })}
                    >
                      #{tg.tag} <span className="count">{tg.count}</span>
                    </button>
                  ))}
                </div>
              </>
            )}
          </>
        )}
      </div>

      {menu && (
        <div
          className="menu glass"
          role="menu"
          style={{
            left: Math.min(menu.x, window.innerWidth - 190),
            top: Math.min(menu.y, window.innerHeight - 130),
          }}
        >
          {menu.note && (
            <>
              <button
                type="button"
                role="menuitem"
                onClick={() => setAsk({ type: "move", note: menu.note! })}
              >
                Rename or move
              </button>
              <button
                type="button"
                role="menuitem"
                className="danger"
                onClick={() => setAsk({ type: "delete", note: menu.note! })}
              >
                Delete
              </button>
            </>
          )}
          {menu.folder !== undefined && (
            <>
              <button
                type="button"
                role="menuitem"
                onClick={() => setAsk({ type: "new", folder: menu.folder! })}
              >
                New note here
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => setAsk({ type: "folder", parent: menu.folder! })}
              >
                New folder inside
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => setAsk({ type: "rename-folder", folder: menu.folder! })}
              >
                Rename or move
              </button>
              <button
                type="button"
                role="menuitem"
                className="danger"
                onClick={() => void act(() => api.folderDelete(menu.folder!), "Folder removed.")}
              >
                Delete (when empty)
              </button>
            </>
          )}
        </div>
      )}

      {ask?.type === "new" && (
        <NewNoteDialog
          folder={ask.folder}
          folders={listing.folders}
          onCreate={createNote}
          onClose={() => setAsk(null)}
        />
      )}
      {ask?.type === "folder" && (
        <PromptDialog
          title="New folder"
          label="Folder name"
          action="Create"
          onSubmit={(name) => act(() => api.folderCreate(ask.parent ? `${ask.parent}/${name}` : name))}
          onClose={() => setAsk(null)}
        />
      )}
      {ask?.type === "move" && (
        <PromptDialog
          title="Rename or move note"
          label="Path in the vault"
          initial={ask.note.path.replace(/\.md$/, "")}
          action="Apply"
          hint="Links that point to this note are updated."
          onSubmit={(to) =>
            act(async () => {
              const report = await api.rename(ask.note.path, `${to}.md`);
              if (current === ask.note.path) set({ current: report.path });
              toast(
                report.updated.length > 0
                  ? `Done. Links updated in ${report.updated.length} ${report.updated.length === 1 ? "note" : "notes"}.`
                  : "Done.",
                "ok",
              );
            })
          }
          onClose={() => setAsk(null)}
        />
      )}
      {ask?.type === "rename-folder" && (
        <PromptDialog
          title="Rename or move folder"
          label="Folder path"
          initial={ask.folder}
          action="Apply"
          hint="Links written as a note name keep working."
          onSubmit={(to) => act(() => api.folderRename(ask.folder, to))}
          onClose={() => setAsk(null)}
        />
      )}
      {ask?.type === "delete" && (
        <ConfirmDialog
          title="Delete this note?"
          action="Move to trash"
          onConfirm={() =>
            act(async () => {
              await api.remove(ask.note.path);
              if (current === ask.note.path) set({ current: null });
            }, `Moved "${ask.note.name}" to the vault's .trash folder.`)
          }
          onClose={() => setAsk(null)}
        >
          "{ask.note.name}" moves to the vault's .trash folder, where it can be recovered.
        </ConfirmDialog>
      )}
    </aside>
  );
}

export function NewNoteDialog(props: {
  folder: string;
  folders: string[];
  initialName?: string;
  onCreate: (folder: string, name: string, template?: string) => Promise<string | null>;
  onClose: () => void;
}) {
  const [name, setName] = useState(props.initialName ?? "");
  const [kind, setKind] = useState("note");
  const [folder, setFolder] = useState(props.folder);
  const [touched, setTouched] = useState(props.folder !== "");
  const submit = async () => {
    if (!name.trim()) return;
    if ((await props.onCreate(folder, name.trim(), kind === "note" ? undefined : kind)) !== null)
      props.onClose();
  };
  return (
    <Dialog
      title="New note"
      onClose={props.onClose}
      narrow
      foot={
        <>
          <button type="button" className="quiet-button" onClick={props.onClose}>
            Cancel
          </button>
          <button type="button" className="primary-button" disabled={!name.trim()} onClick={submit}>
            Create
          </button>
        </>
      }
    >
      <label className="field">
        Name
        <input
          value={name}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void submit()}
          spellCheck={false}
        />
      </label>
      <div className="row">
        <label className="field" style={{ width: 130 }}>
          Type
          <select
            value={kind}
            onChange={(e) => {
              setKind(e.target.value);
              if (!touched) setFolder(TEMPLATE_FOLDER[e.target.value] ?? "");
            }}
          >
            <option value="note">Note</option>
            <option value="idea">Idea</option>
            <option value="source">Source</option>
            <option value="concept">Concept</option>
          </select>
        </label>
        <label className="field grow">
          Folder
          <select
            value={folder}
            onChange={(e) => {
              setFolder(e.target.value);
              setTouched(true);
            }}
          >
            <option value="">(vault root)</option>
            {[...new Set([...props.folders, folder].filter(Boolean))].sort().map((f) => (
              <option key={f} value={f}>
                {f}
              </option>
            ))}
          </select>
        </label>
      </div>
    </Dialog>
  );
}
