// "Put on a board" on a page: pick a board, or name a new one.
import { LayoutDashboard } from "lucide-react";
import { useId, useState } from "react";
import { isBoard, useStore } from "../../../core/store";
import { Dialog, IconButton, KindDot } from "../../../design/ui";
import { putOn, putOnNew } from "./board";
import { toast } from "../../../theme-kit/ui/toast";

export function PutOnBoard(props: { path: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <IconButton
        label="Put on a board"
        icon={<LayoutDashboard aria-hidden />}
        onClick={() => setOpen(true)}
      />
      {open && <BoardChooser path={props.path} onClose={() => setOpen(false)} />}
    </>
  );
}

function BoardChooser(props: { path: string; onClose: () => void }) {
  const files = useStore((s) => s.listing.files);
  const boards = files.filter((f) => isBoard(f.path));
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const form = useId();

  const run = async (work: () => Promise<{ board: string; label: string; added: boolean }>) => {
    const { fail, refresh, open } = useStore.getState();
    setBusy(true);
    try {
      const done = await work();
      await refresh();
      props.onClose();
      toast(done.added ? `Put on "${done.label}".` : `"${done.label}" shows it already.`, "success", {
        action: { label: "Open the board", run: () => void open(done.board) },
      });
    } catch (e) {
      setBusy(false);
      fail(e);
    }
  };

  return (
    <Dialog title="Put on a board" onClose={props.onClose} narrow>
      {boards.length > 0 && (
        <ul className="board-choices">
          {boards.map((board) => (
            <li key={board.path}>
              <button
                type="button"
                className="btn ghost"
                disabled={busy}
                onClick={() =>
                  void run(async () => ({
                    board: board.path,
                    label: board.name,
                    added: await putOn(board.path, props.path),
                  }))
                }
              >
                <KindDot kind="board" />
                <span className="truncate">{board.name}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <form
        id={form}
        className="board-new"
        onSubmit={(e) => {
          e.preventDefault();
          const title = name.trim();
          if (title)
            void run(async () => ({ board: await putOnNew(title, props.path), label: title, added: true }));
        }}
      >
        <label className="field">
          New board
          <input
            className="input"
            value={name}
            placeholder="Name"
            spellCheck={false}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        <button type="submit" className="btn" disabled={busy || !name.trim()}>
          Create
        </button>
      </form>
    </Dialog>
  );
}
