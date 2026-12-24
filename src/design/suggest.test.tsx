// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { SuggestInput } from "./SuggestInput";

afterEach(cleanup);

function Field() {
  const [value, setValue] = useState("");
  return (
    <SuggestInput aria-label="Topic" value={value} onChange={setValue} suggestions={["focus", "memory"]} />
  );
}

describe("SuggestInput", () => {
  it("offers known words that hold what is typed, and keeps any other word", () => {
    render(<Field />);
    const field = screen.getByRole<HTMLInputElement>("combobox", { name: "Topic" });
    fireEvent.change(field, { target: { value: "mem" } });
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["memory"]);
    fireEvent.change(field, { target: { value: "sleep" } });
    expect(screen.queryAllByRole("option")).toEqual([]);
    expect(field.value).toBe("sleep");
  });

  it("chooses with the keyboard, and Escape only closes the list", () => {
    render(<Field />);
    const field = screen.getByRole<HTMLInputElement>("combobox", { name: "Topic" });
    fireEvent.keyDown(field, { key: "ArrowDown" });
    fireEvent.keyDown(field, { key: "Escape" });
    expect(screen.queryAllByRole("option")).toEqual([]);
    fireEvent.keyDown(field, { key: "ArrowDown" });
    fireEvent.keyDown(field, { key: "Enter" });
    expect(field.value).toBe("focus");
  });
});
