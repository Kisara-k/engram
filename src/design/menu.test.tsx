// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Dialog, Menu, type MenuItem } from "./ui.tsx";

afterEach(cleanup);

const key = (name: string) => fireEvent.keyDown(document.activeElement!, { key: name });
const focused = () => document.activeElement?.textContent;
const trigger = () => screen.getByRole("button", { name: "Actions" });

function items(extra: MenuItem[] = []) {
  const chosen = vi.fn();
  return {
    chosen,
    list: [
      { label: "Rename", onSelect: () => chosen("Rename") },
      { label: "Merge", onSelect: () => chosen("Merge"), disabled: true },
      { label: "Remove", onSelect: () => chosen("Remove"), danger: true },
      ...extra,
    ],
  };
}

function open() {
  const t = trigger();
  act(() => t.focus());
  fireEvent.click(t);
}

describe("Menu", () => {
  it("opens from its button and focuses the first item", () => {
    render(<Menu label="Actions" items={items().list} />);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(trigger().getAttribute("aria-expanded")).toBe("false");
    open();
    expect(screen.getByRole("menu", { name: "Actions" })).toBeTruthy();
    expect(trigger().getAttribute("aria-expanded")).toBe("true");
    expect(focused()).toBe("Rename");
  });

  it("moves with the arrows, Home and End, past disabled items", () => {
    render(<Menu label="Actions" items={items().list} />);
    open();
    key("ArrowDown");
    expect(focused()).toBe("Remove");
    key("ArrowDown");
    expect(focused()).toBe("Rename");
    key("ArrowUp");
    expect(focused()).toBe("Remove");
    key("Home");
    expect(focused()).toBe("Rename");
    key("End");
    expect(focused()).toBe("Remove");
  });

  it("opens with the arrow keys on its button, ArrowUp at the last item", () => {
    render(<Menu label="Actions" items={items().list} />);
    act(() => trigger().focus());
    key("ArrowUp");
    expect(focused()).toBe("Remove");
    key("Escape");
    key("ArrowDown");
    expect(focused()).toBe("Rename");
  });

  it("closes on Escape and Tab and returns focus", () => {
    render(<Menu label="Actions" items={items().list} />);
    for (const name of ["Escape", "Tab"]) {
      open();
      key(name);
      expect(screen.queryByRole("menu")).toBeNull();
      expect(document.activeElement).toBe(trigger());
    }
  });

  it("chooses an item once, closes and returns focus", () => {
    const { chosen, list } = items();
    render(<Menu label="Actions" items={list} />);
    open();
    fireEvent.click(screen.getByRole("menuitem", { name: "Remove" }));
    expect(chosen.mock.calls).toEqual([["Remove"]]);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(trigger());
  });

  it("closes on a press outside and on a second click of its button", () => {
    render(<Menu label="Actions" items={items().list} />);
    open();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
    open();
    fireEvent.pointerDown(trigger());
    fireEvent.click(trigger());
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("marks a chosen item, a disabled item and a disabled menu", () => {
    const { list } = items([{ label: "Sort by name", onSelect: () => {}, checked: true }]);
    const shown = render(<Menu label="Actions" items={list} />);
    open();
    expect(screen.getByRole("menuitemcheckbox", { name: "Sort by name" }).getAttribute("aria-checked")).toBe(
      "true",
    );
    expect(screen.getByRole<HTMLButtonElement>("menuitem", { name: "Merge" }).disabled).toBe(true);
    key("Escape");
    shown.rerender(<Menu label="Actions" items={list} disabled />);
    fireEvent.click(trigger());
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("keeps its keys and clicks from what it was opened in", () => {
    const onClose = vi.fn();
    const onClick = vi.fn();
    render(
      <Dialog title="Move" onClose={onClose}>
        <div onClick={onClick}>
          <Menu label="Actions" items={items().list} />
        </div>
      </Dialog>,
    );
    open();
    expect(onClick).not.toHaveBeenCalled();
    key("Escape");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(onClose).not.toHaveBeenCalled();
    open();
    fireEvent.click(screen.getByRole("menuitem", { name: "Rename" }));
    expect(onClick).not.toHaveBeenCalled();
  });
});
