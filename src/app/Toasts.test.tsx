// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { useStore } from "../core/store";
import { toast as kitToast } from "../theme-kit/ui/toast";
import { Toasts } from "./Toasts";

beforeEach(() => {
  vi.useFakeTimers();
  // jsdom has no top layer, and takes what would be in it for hidden.
  HTMLElement.prototype.showPopover = vi.fn();
  HTMLElement.prototype.hidePopover = vi.fn();
  useStore.setState({ toasts: [] });
});
afterEach(() => {
  act(() => void vi.runAllTimers());
  cleanup();
  vi.useRealTimers();
});

it("offers the Undo of the kit's settings panel, once", () => {
  const undo = vi.fn();
  render(<Toasts />);
  act(() => void kitToast("Preset deleted", "success", { undo }));
  fireEvent.click(screen.getByRole("button", { name: "Undo", hidden: true }));
  expect(undo).toHaveBeenCalledTimes(1);
  act(() => void vi.advanceTimersByTime(200));
  expect(screen.queryByText("Preset deleted")).toBeNull();
});

it("closes a message of the app by itself, but not under the pointer", () => {
  render(<Toasts />);
  act(() => useStore.getState().toast("The idea is saved.", "ok"));
  const stack = document.querySelector(".toasts")!;
  fireEvent.pointerEnter(stack);
  act(() => void vi.advanceTimersByTime(60_000));
  expect(screen.getByText("The idea is saved.")).toBeTruthy();
  fireEvent.pointerLeave(stack);
  act(() => void vi.advanceTimersByTime(4200));
  expect(screen.queryByText("The idea is saved.")).toBeNull();
});
