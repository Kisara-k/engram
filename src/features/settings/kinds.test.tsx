// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Rail } from "../../app/Rail";
import { api, type AppInfo, type Settings } from "../../core/api";
import { pluralOf } from "../../core/kinds";
import { kindColor, useStore } from "../../core/store";
import { currentToasts } from "../../theme-kit/ui/toast";
import { Kinds } from "./Kinds";

const start: Settings = {
  location: null,
  appearance: { base_tint: "", accent: "", solid: false },
  agent_access: false,
  keep_running: null,
  notify_finished: true,
  capture_shortcut: "Ctrl+Alt+E",
  graph_groups: [],
  kinds: [{ name: "question", plural: "Questions", about: "" }],
  source_types: [{ name: "article", about: "This is an article." }],
};
const info = (settings: Settings): AppInfo => ({
  settings,
  ai_ready: false,
  brain: null,
  proposed_location: "",
});
const initial = useStore.getState();
beforeEach(() => {
  useStore.setState(initial, true);
  useStore.setState({ info: info(start) });
  // Answers as the back end does: with the settings as they are now.
  vi.spyOn(api, "settingsSet").mockImplementation((patch) =>
    Promise.resolve(info({ ...useStore.getState().info!.settings, ...patch })),
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("kinds of notes and types of source", () => {
  it("adds a kind, which then stands in the rail with a colour of its own", async () => {
    render(
      <>
        <Rail />
        <Kinds />
      </>,
    );
    expect(kindColor("recipe")).toBe("var(--app-kind-note)");
    fireEvent.change(screen.getByLabelText("New kind, such as recipe"), { target: { value: "recipe" } });
    fireEvent.click(screen.getAllByRole("button", { name: "Add" })[0]);
    await waitFor(() => expect(screen.getByRole("button", { name: "Recipes" })).toBeTruthy());
    expect(kindColor("recipe")).toBe("var(--app-kind-own)");

    const about = screen.getByLabelText("What to look for: recipe");
    fireEvent.change(about, { target: { value: "Dishes" } });
    fireEvent.blur(about);
    await waitFor(() => expect(useStore.getState().info?.settings.kinds[1].about).toBe("Dishes"));

    fireEvent.click(screen.getByRole("button", { name: "Remove recipe" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Recipes" })).toBeNull());
  });

  it("puts a removed kind back in its place, beside what was added since", async () => {
    const named = (...names: string[]) => names.map((name) => ({ name, plural: name, about: `${name}?` }));
    const kinds = () => useStore.getState().info!.settings.kinds.map((k) => k.name);
    const first = named("question", "recipe", "essay");
    useStore.setState({ info: info({ ...start, kinds: first }) });
    render(<Kinds />);
    fireEvent.click(screen.getByRole("button", { name: "Remove recipe" }));
    await waitFor(() => expect(currentToasts().at(-1)?.text).toBe('"Recipe" removed'));
    const { undo } = currentToasts().at(-1)!;
    useStore.setState({
      info: info({ ...start, kinds: [...useStore.getState().info!.settings.kinds, ...named("trip")] }),
    });
    await undo!();
    await undo!();
    expect(kinds()).toEqual(["question", "recipe", "essay", "trip"]);
    expect(useStore.getState().info!.settings.kinds[1]).toEqual(first[1]);
  });

  it("keeps the type every other source falls back to", () => {
    render(<Kinds />);
    expect(screen.getByRole("button", { name: "Remove question" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Remove article" })).toBeNull();
  });

  it("names the list of a kind", () => {
    expect(["recipe", "case study", "journal", "box", "essay"].map(pluralOf)).toEqual([
      "Recipes",
      "Case studies",
      "Journal",
      "Boxes",
      "Essays",
    ]);
  });
});
