// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { EmptyState, ErrorState, LoadingRows, SidePanel } from "./ui.tsx";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });

describe("EmptyState", () => {
  it("says one sentence and offers one action", () => {
    const onClick = vi.fn();
    const shown = render(
      <EmptyState action={{ label: "Add a source", onClick, primary: true }}>
        Sources you add appear here.
      </EmptyState>,
    );
    expect(screen.getByText("Sources you add appear here.")).toBeTruthy();
    expect(button("Add a source").className).toBe("primary-button");
    fireEvent.click(button("Add a source"));
    expect(onClick).toHaveBeenCalledTimes(1);
    shown.rerender(<EmptyState action={{ label: "New note", onClick, disabled: true }}>None.</EmptyState>);
    expect(button("New note").className).toBe("soft-button");
    expect(button("New note").disabled).toBe(true);
    shown.rerender(<EmptyState>None.</EmptyState>);
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("LoadingRows", () => {
  it("shows nothing for 150ms, then skeletons with a name", () => {
    vi.useFakeTimers();
    render(<LoadingRows rows={3} shape="cards" />);
    expect(screen.queryByRole("status")).toBeNull();
    act(() => vi.advanceTimersByTime(149));
    expect(screen.queryByRole("status")).toBeNull();
    act(() => vi.advanceTimersByTime(1));
    const status = screen.getByRole("status", { name: "Loading" });
    expect(status.className).toBe("skeleton cards");
    expect(status.querySelectorAll("span[aria-hidden]")).toHaveLength(3);
  });
});

describe("ErrorState", () => {
  it("says what failed, why, and offers ways on", () => {
    const retry = vi.fn();
    const source = vi.fn();
    render(
      <ErrorState
        title="This note could not be opened."
        reason="The file is in use."
        actions={[
          { label: "Try again", onClick: retry },
          { label: "Open in source mode", onClick: source },
        ]}
      />,
    );
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("This note could not be opened.");
    expect(alert.textContent).toContain("The file is in use.");
    fireEvent.click(button("Try again"));
    fireEvent.click(button("Open in source mode"));
    expect(retry).toHaveBeenCalledTimes(1);
    expect(source).toHaveBeenCalledTimes(1);
  });
});

describe("SidePanel", () => {
  it("is named by its title and closes by its button and by Escape", () => {
    const onClose = vi.fn();
    render(
      <SidePanel title="Connections" onClose={onClose}>
        <button type="button">Inside</button>
      </SidePanel>,
    );
    const panel = screen.getByRole("complementary", { name: "Connections" });
    // Beside the view it takes no focus by itself.
    expect(document.activeElement).toBe(document.body);
    fireEvent.click(button("Close panel"));
    fireEvent.keyDown(button("Inside"), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(panel.className).not.toContain("overlay");
  });

  it("as the peek takes focus and gives it back", () => {
    const view = (open: boolean) => (
      <>
        <button type="button">Opener</button>
        {open && (
          <SidePanel title="Deep Work" overlay onClose={() => {}}>
            text
          </SidePanel>
        )}
      </>
    );
    const shown = render(view(false));
    act(() => button("Opener").focus());
    shown.rerender(view(true));
    expect(document.activeElement).toBe(button("Close panel"));
    expect(screen.getByRole("complementary").className).toContain("overlay");
    shown.rerender(view(false));
    expect(document.activeElement).toBe(button("Opener"));
  });
});
