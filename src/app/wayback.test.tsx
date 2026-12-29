// @vitest-environment jsdom
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { useEffect, useRef, useState } from "react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { useStore } from "../core/store";
import { useWayBack } from "./wayback";

/** A list that loads after it is shown, and another place. */
function Stage() {
  const stage = useRef<HTMLDivElement>(null);
  const at = useStore((s) => s.place.at);
  const [loaded, setLoaded] = useState(false);
  useWayBack(stage);
  useEffect(() => {
    setLoaded(false);
    const timer = window.setTimeout(() => setLoaded(true), 30);
    return () => window.clearTimeout(timer);
  }, [at]);
  return (
    <div ref={stage}>
      {at === "home" && loaded && (
        <div className="list" data-testid="list" key="list">
          {["A", "B"].map((name, r) => (
            <div key={name} data-row={`${name}.md`}>
              <button type="button" data-cell={`${r}:0`}>
                {name}
              </button>
            </div>
          ))}
        </div>
      )}
      {at === "graph" && <p>Graph</p>}
    </div>
  );
}

const initial = useStore.getState();
beforeEach(() => useStore.setState(initial, true));
afterEach(cleanup);

it("shows a list as it was left when stepping back, and from its top when gone to anew", async () => {
  render(<Stage />);
  const list = await screen.findByTestId("list");
  list.scrollTop = 240;
  screen.getByText("B").focus();
  await act(() => useStore.getState().go({ at: "graph" }));
  await act(() => useStore.getState().back());
  const again = await screen.findByTestId("list");
  expect(again).not.toBe(list);
  await waitFor(() => expect(again.scrollTop).toBe(240));
  await waitFor(() => expect(document.activeElement).toBe(screen.getByText("B")));
  await act(() => useStore.getState().go({ at: "graph" }));
  await act(() => useStore.getState().go({ at: "home" }));
  const anew = await screen.findByTestId("list");
  await new Promise((done) => setTimeout(done, 60));
  expect(anew.scrollTop).toBe(0);
});
