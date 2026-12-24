// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  Chip,
  IconButton,
  ImportanceChip,
  KindChip,
  Pill,
  RevealGroup,
  StrengthBars,
  type Kind,
} from "./ui.tsx";

afterEach(cleanup);
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });

describe("Pill and Chip", () => {
  it("is text until it can be clicked", () => {
    render(<Pill>learning</Pill>);
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.getByText("learning").className).toBe("pill");
  });

  it("is a button when it can be clicked, with its selected and disabled states", () => {
    const onClick = vi.fn();
    const shown = render(
      <Pill size="note" onClick={onClick} selected>
        learning
      </Pill>,
    );
    const pill = button("learning");
    expect(pill.className).toBe("pill note");
    expect(pill.getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(pill);
    expect(onClick).toHaveBeenCalledTimes(1);
    shown.rerender(
      <Pill onClick={onClick} disabled>
        learning
      </Pill>,
    );
    fireEvent.click(button("learning"));
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("has a remove button of its own that is hidden only by sight", () => {
    const onClick = vi.fn();
    const onRemove = vi.fn();
    render(
      <Pill onClick={onClick} onRemove={onRemove}>
        learning
      </Pill>,
    );
    const remove = button("Remove learning");
    expect(remove.classList).toContain("reveal");
    expect(remove.tabIndex).toBe(0);
    expect(remove.closest(".reveal-group")?.classList).toContain("pill");
    fireEvent.click(remove);
    expect(onRemove).toHaveBeenCalledTimes(1);
    expect(onClick).not.toHaveBeenCalled();
    fireEvent.click(button("learning"));
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("shows a chip with the kind's dot and names its remove button from the text", () => {
    const shown = render(
      <Chip kind="source" onRemove={() => {}}>
        Deep Work
      </Chip>,
    );
    expect(shown.container.querySelector<HTMLElement>(".dot")?.style.background).toBe(
      "var(--app-kind-source)",
    );
    expect(button("Remove Deep Work")).toBeTruthy();
  });
});

describe("KindChip", () => {
  it("shows a dot and a name for each of the seven kinds", () => {
    const kinds: [Kind, string][] = [
      ["source", "Source"],
      ["idea", "Idea"],
      ["concept", "Concept"],
      ["question", "Question"],
      ["journal", "Journal"],
      ["note", "Note"],
      ["board", "Board"],
    ];
    for (const [kind, label] of kinds) {
      const shown = render(<KindChip kind={kind} />);
      const dot = shown.container.querySelector<HTMLElement>(".dot")!;
      expect(dot.style.background).toBe(`var(--app-kind-${kind})`);
      expect(dot.getAttribute("aria-hidden")).toBe("true");
      expect(shown.container.textContent).toBe(label);
      cleanup();
    }
  });
});

describe("ImportanceChip", () => {
  it("reads High and says of what; low and unset show nothing", () => {
    const shown = render(<ImportanceChip importance="high" />);
    expect(shown.container.textContent).toBe("High importance");
    for (const importance of ["low", null, undefined] as const) {
      shown.rerender(<ImportanceChip importance={importance} />);
      expect(shown.container.textContent).toBe("");
    }
  });
});

describe("StrengthBars", () => {
  it("fills one, two or three bars and is named by the word", () => {
    const shown = render(<StrengthBars strength="weak" />);
    for (const [strength, filled] of [
      ["weak", 1],
      ["medium", 2],
      ["strong", 3],
    ] as const) {
      shown.rerender(<StrengthBars strength={strength} />);
      const bars = screen.getByRole("img", { name: strength });
      expect(bars.title).toBe(strength);
      expect(bars.querySelectorAll("i")).toHaveLength(3);
      expect(bars.querySelectorAll("i.filled")).toHaveLength(filled);
    }
  });
});

describe("IconButton", () => {
  it("has a name and a tooltip, a pressed state and a disabled state", () => {
    const onClick = vi.fn();
    const shown = render(<IconButton label="Pin" icon="p" pressed onClick={onClick} />);
    const pin = button("Pin");
    expect(pin.title).toBe("Pin");
    expect(pin.type).toBe("button");
    expect(pin.getAttribute("aria-pressed")).toBe("true");
    pin.focus();
    expect(document.activeElement).toBe(pin);
    shown.rerender(<IconButton label="Pin" icon="p" tiny disabled onClick={onClick} />);
    expect(pin.className).toBe("btn ghost icon small");
    expect(pin.hasAttribute("aria-pressed")).toBe(false);
    fireEvent.click(pin);
    expect(onClick).not.toHaveBeenCalled();
  });
});

describe("RevealGroup", () => {
  it("keeps its hidden controls in the page and reachable by focus", () => {
    render(
      <RevealGroup controls={<IconButton label="Rename" icon="r" />}>
        <span>A topic</span>
      </RevealGroup>,
    );
    const rename = button("Rename");
    expect(rename.closest(".reveal")?.parentElement?.className).toBe("reveal-group");
    rename.focus();
    expect(document.activeElement).toBe(rename);
  });
});
