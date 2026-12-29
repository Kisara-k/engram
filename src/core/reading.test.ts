// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { continueReading, finishedTexts, finishReading, keepReadingPlace, readingPlace } from "./reading";

const place = (path: string, at: number) => ({ path, block: "p3", part: 0.4, at });
beforeEach(() => localStorage.clear());

describe("where to go on reading", () => {
  const book = ["1.md", "2.md", "3.md"];

  it("is the latest place, then the chapter after the one read, then nowhere", () => {
    expect(continueReading(book)).toBeNull();
    keepReadingPlace(place("2.md", 1));
    keepReadingPlace(place("other.md", 2));
    expect(continueReading(book)?.path).toBe("2.md");
    finishReading("2.md");
    expect(readingPlace("2.md")).toBeNull();
    expect(finishedTexts()).toEqual(["2.md"]);
    expect(continueReading(book)).toEqual({ path: "3.md", place: null });
    finishReading("3.md");
    expect(continueReading(book)).toBeNull();
  });
});
