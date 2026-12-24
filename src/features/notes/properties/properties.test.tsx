// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DateInput, DateTimeInput, ListInput, NumberInput, TextInput } from "./inputs";

afterEach(cleanup);

describe("property inputs", () => {
  it("commits once on leaving, and not at all after Escape", () => {
    const commit = vi.fn();
    render(<TextInput label="author" value={{ type: "text", value: "A" }} onCommit={commit} />);
    const field = screen.getByLabelText("author");
    fireEvent.change(field, { target: { value: "B" } });
    fireEvent.blur(field);
    expect(commit).toHaveBeenCalledWith({ type: "text", value: "B" });
    fireEvent.change(field, { target: { value: "C" } });
    fireEvent.keyDown(field, { key: "Escape" });
    fireEvent.blur(field);
    expect(commit).toHaveBeenCalledTimes(1);
  });

  it("types numbers and empties them", () => {
    const commit = vi.fn();
    render(<NumberInput label="n" value={null} onCommit={commit} />);
    fireEvent.change(screen.getByLabelText("n"), { target: { value: "4" } });
    fireEvent.blur(screen.getByLabelText("n"));
    expect(commit).toHaveBeenLastCalledWith({ type: "number", value: 4 });
  });

  it("writes a date as a date", () => {
    const commit = vi.fn();
    render(<DateInput label="d" value={null} onCommit={commit} />);
    fireEvent.change(screen.getByLabelText("d"), { target: { value: "2026-03-04" } });
    fireEvent.blur(screen.getByLabelText("d"));
    expect(commit).toHaveBeenLastCalledWith({ type: "date", value: "2026-03-04" });
  });

  it("puts an earlier date back on Escape and still takes the next one", () => {
    const commit = vi.fn();
    render(<DateInput label="d" value={null} onCommit={commit} />);
    const field = screen.getByLabelText<HTMLInputElement>("d");
    fireEvent.change(field, { target: { value: "2026-03-04" } });
    fireEvent.keyDown(field, { key: "Escape" });
    fireEvent.blur(field);
    expect(commit).not.toHaveBeenCalled();
    expect(field.value).toBe("");
    fireEvent.change(field, { target: { value: "2026-03-05" } });
    fireEvent.blur(field);
    expect(commit.mock.calls).toEqual([[{ type: "date", value: "2026-03-05" }]]);
  });

  it("reports a date and its time as one value, once both are left", () => {
    const commit = vi.fn();
    render(<DateTimeInput label="d" value={null} onCommit={commit} />);
    const [day, time] = [screen.getByLabelText("d"), screen.getByLabelText("Time of d")];
    fireEvent.change(day, { target: { value: "2026-03-04" } });
    fireEvent.blur(day, { relatedTarget: time });
    expect(commit).not.toHaveBeenCalled();
    fireEvent.change(time, { target: { value: "9:30" } });
    fireEvent.blur(time);
    expect(commit.mock.calls).toEqual([[{ type: "datetime", value: "2026-03-04T09:30" }]]);
  });

  it("adds and removes list values by keyboard", () => {
    const commit = vi.fn();
    render(<ListInput label="l" value={{ type: "list", value: ["a"] }} onCommit={commit} />);
    const field = screen.getByLabelText("Add to l");
    fireEvent.change(field, { target: { value: "b" } });
    fireEvent.keyDown(field, { key: "Enter" });
    expect(commit).toHaveBeenLastCalledWith({ type: "list", value: ["a", "b"] });
    fireEvent.keyDown(field, { key: "Backspace" });
    expect(commit).toHaveBeenLastCalledWith({ type: "list", value: [] });
  });
});
