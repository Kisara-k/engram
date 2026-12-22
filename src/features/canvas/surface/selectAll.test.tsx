// @vitest-environment jsdom
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { serializeCanvas, parseCanvas } from "../model";
import { CanvasView } from "../CanvasView";

const board = serializeCanvas(
  parseCanvas(
    serializeCanvas({
      nodes: [
        { id: "a", type: "text", x: 0, y: 0, width: 100, height: 60, text: "one" },
        { id: "b", type: "text", x: 200, y: 0, width: 100, height: 60, text: "two" },
      ],
      edges: [],
    }),
  ),
);

beforeAll(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  vi.stubGlobal(
    "DOMMatrixReadOnly",
    class {
      m22 = 1;
    },
  );
});
afterEach(cleanup);

describe("board", () => {
  it("selects every card on Ctrl+A with focus outside it, and leaves a field alone", async () => {
    const { container } = render(
      <>
        <input aria-label="elsewhere" />
        <CanvasView path="Map.canvas" load={async () => board} save={async () => {}} />
      </>,
    );
    await waitFor(() => expect(container.querySelectorAll(".react-flow__node")).toHaveLength(2));
    const selected = () => container.querySelectorAll(".react-flow__node.selected").length;

    const field = container.querySelector("input")!;
    expect(fireEvent.keyDown(field, { key: "a", ctrlKey: true })).toBe(true);
    expect(selected()).toBe(0);

    // False: the page's own "select all" was prevented.
    expect(fireEvent.keyDown(document.body, { key: "a", ctrlKey: true })).toBe(false);
    await waitFor(() => expect(selected()).toBe(2));
  });
});
