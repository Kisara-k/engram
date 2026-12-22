import { describe, expect, it } from "vitest";
import { parseCanvas, serializeCanvas, updateNode } from "../model";
import { CanvasSession } from "./session";

const source = serializeCanvas({
  nodes: [{ id: "a", type: "text", x: 0, y: 0, width: 100, height: 60, text: "one" }],
  edges: [],
});

function open() {
  const disk = { text: source, fail: false, saves: [] as string[] };
  const session = new CanvasSession("Map.canvas", {
    load: async () => disk.text,
    save: async (_path, text, label) => {
      if (disk.fail) throw new Error("The file changed.");
      disk.text = text;
      disk.saves.push(label);
    },
  });
  const present = () => session.getState().stack.present;
  const move = (x: number, label = "Move card") => session.edit(updateNode(present(), "a", { x }), label);
  return { disk, session, present, move };
}

describe("canvas session", () => {
  it("saves each gesture, undo and redo with its label", async () => {
    const { disk, session, present, move } = open();
    await session.open();
    move(20);
    move(20);
    move(40);
    session.undo();
    session.redo();
    await session.flush();
    expect(disk.saves).toEqual(["Move card", "Move card", "Undo: Move card", "Redo: Move card"]);
    expect(parseCanvas(disk.text).nodes[0].x).toBe(40);
    expect(present().nodes[0].x).toBe(40);
  });

  it("does not reload after its own save and adopts an outside change", async () => {
    const { disk, session, present, move } = open();
    await session.open();
    move(20);
    expect(await session.changedOnDisk()).toBe("same");
    expect(session.getState().stack.past).toHaveLength(1);
    disk.text = disk.text.replace("one", "two");
    expect(await session.changedOnDisk()).toBe("adopted");
    expect(present().nodes[0].text).toBe("two");
    expect(session.getState().stack.past).toHaveLength(0);
  });

  it("asks which version to keep when a save could not land", async () => {
    const { disk, session, present, move } = open();
    await session.open();
    disk.text = source.replace("one", "theirs");
    disk.fail = true;
    move(20);
    await expect(session.flush()).rejects.toThrow("changed");
    expect(await session.changedOnDisk()).toBe("conflict");
    move(60);
    expect(present().nodes[0].x).toBe(20);
    disk.fail = false;
    session.keepMine();
    await session.flush();
    expect(parseCanvas(disk.text).nodes[0]).toMatchObject({ x: 20, text: "one" });
    expect(disk.saves).toEqual(["Keep this version"]);
  });

  it("keeps an unfinished edit for the choice and can take the file", async () => {
    const { disk, session, present } = open();
    await session.open();
    disk.text = source.replace("one", "theirs");
    expect(await session.changedOnDisk(updateNode(present(), "a", { text: "mine" }))).toBe("conflict");
    expect(present().nodes[0].text).toBe("mine");
    session.useFile();
    expect(present().nodes[0].text).toBe("theirs");
  });

  it("reports a file that is not a canvas", async () => {
    const { disk, session } = open();
    disk.text = "# a note";
    await session.open();
    expect(session.getState()).toMatchObject({ status: "error" });
    expect(session.getState().error).toContain("is not a board");
  });
});
