// Every shared component in each of its states, for looking at. `pnpm dev`, then
// /src/design/harness/index.html. The pointer and keyboard states of the columns "hover" and
// "focus" are drawn without a pointer: the sheets' own rules are copied with `:hover` and the focus
// selectors turned into attributes, so what is shown is what the app's rules give.
import { Pencil, Pin, Trash2 } from "lucide-react";
import { type ReactNode, StrictMode, useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import "../tokens.css";
import "../base.css";
import "../controls.css";
import "../shell.css";
import "./harness.css";
import {
  Chip,
  EmptyState,
  ErrorState,
  IconButton,
  ImportanceChip,
  KindChip,
  KindDot,
  LoadingRows,
  Menu,
  MenuList,
  Pill,
  RevealGroup,
  SidePanel,
  StrengthBars,
  type Kind,
} from "../ui.tsx";

/** Adds, for each rule with a pointer or focus state, a copy that an attribute switches on. */
function forceStates() {
  const copy = (rules: CSSRuleList): string =>
    [...rules]
      .map((rule) => {
        if (rule instanceof CSSStyleRule) {
          const selector = rule.selectorText
            .replace(/:focus-visible/g, "[data-force-focus]")
            .replace(/:focus-within/g, "[data-force-within]")
            .replace(/:hover/g, "[data-force-hover]")
            .replace(/(\.menu button):focus/g, "$1[data-force-focus]");
          return selector === rule.selectorText ? "" : `${selector}{${rule.style.cssText}}`;
        }
        return "";
      })
      .join("\n");
  const style = document.createElement("style");
  style.textContent = [...document.styleSheets].map((sheet) => copy(sheet.cssRules)).join("\n");
  document.head.append(style);
}

type State = "rest" | "hover" | "focus" | "disabled" | "selected";

/** One state of one component. `target` picks the element that is hovered or focused. */
function Cell(props: { state: State; target?: string; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (props.state !== "hover" && props.state !== "focus") return;
    const found = box.current?.querySelector(props.target ?? "button");
    if (!found) return;
    found.setAttribute(`data-force-${props.state}`, "");
    for (let at: Element | null = found; at && at !== box.current; at = at.parentElement) {
      at.setAttribute(props.state === "hover" ? "data-force-hover" : "data-force-within", "");
    }
  });
  return (
    <div className="cell" ref={box}>
      <small>{props.state}</small>
      {props.children}
    </div>
  );
}

function Section(props: { title: string; children: ReactNode }) {
  return (
    <section>
      <h2>{props.title}</h2>
      <div className="states">{props.children}</div>
    </section>
  );
}

const noop = () => {};
const KINDS: Kind[] = ["source", "idea", "concept", "question", "journal", "note", "board"];
const ITEMS = [
  { label: "Rename", icon: <Pencil aria-hidden />, onSelect: noop },
  { label: "Sort by name", onSelect: noop, checked: true },
  { label: "Merge", onSelect: noop, disabled: true },
  { label: "Remove", icon: <Trash2 aria-hidden />, onSelect: noop, danger: true },
];
const ACTION = { label: "Add a source", onClick: noop };

function Gallery() {
  const [peek, setPeek] = useState(false);
  const [menu, setMenu] = useState(false);
  useEffect(forceStates, []);
  return (
    <div className="workspace">
      <main className="gallery glass">
        <Section title="Pill">
          {(["rest", "hover", "focus"] as const).map((state) => (
            <Cell key={state} state={state}>
              <Pill onClick={noop}>learning/memory</Pill>
              <Pill size="note" onClick={noop}>
                in note text
              </Pill>
              <Pill onClick={noop} onRemove={noop}>
                removable
              </Pill>
            </Cell>
          ))}
          <Cell state="disabled">
            <Pill onClick={noop} disabled>
              learning/memory
            </Pill>
            <Pill onClick={noop} onRemove={noop} disabled>
              removable
            </Pill>
          </Cell>
          <Cell state="selected">
            <Pill onClick={noop} selected>
              learning/memory
            </Pill>
            <Pill onClick={noop} onRemove={noop} selected>
              removable
            </Pill>
          </Cell>
        </Section>
        <Section title="Chip">
          {(["rest", "hover", "focus"] as const).map((state) => (
            <Cell key={state} state={state}>
              <Chip kind="source" onClick={noop}>
                Deep Work
              </Chip>
              <Chip onRemove={noop}>importance is high</Chip>
            </Cell>
          ))}
          <Cell state="disabled">
            <Chip kind="source" onClick={noop} disabled>
              Deep Work
            </Chip>
            <Chip onRemove={noop} disabled>
              importance is high
            </Chip>
          </Cell>
          <Cell state="selected">
            <Chip kind="source" onClick={noop} selected>
              Deep Work
            </Chip>
            <Chip onClick={noop} onRemove={noop} selected>
              importance is high
            </Chip>
          </Cell>
        </Section>
        <Section title="Removable mark">
          <Cell state="rest">
            <Pill onClick={noop} onRemove={noop}>
              learning/memory
            </Pill>
            <Chip onRemove={noop}>importance is high</Chip>
          </Cell>
          <Cell state="hover" target=".removable">
            <Pill onClick={noop} onRemove={noop}>
              learning/memory
            </Pill>
          </Cell>
          <Cell state="hover" target=".removable">
            <Chip onRemove={noop}>importance is high</Chip>
          </Cell>
          <Cell state="focus" target=".mark-remove">
            <Pill onClick={noop} onRemove={noop}>
              learning/memory
            </Pill>
          </Cell>
          <Cell state="focus" target=".mark-remove">
            <Chip onRemove={noop}>importance is high</Chip>
          </Cell>
        </Section>
        <Section title="Kind, importance and strength">
          <div className="cell">
            <small>kind chips</small>
            <div className="row wrap">
              {KINDS.map((kind) => (
                <KindChip key={kind} kind={kind} />
              ))}
            </div>
          </div>
          <div className="cell">
            <small>kind dots</small>
            <div className="row">
              {[...KINDS, "missing"].map((kind) => (
                <KindDot key={kind} kind={kind} />
              ))}
            </div>
          </div>
          <div className="cell">
            <small>importance</small>
            <ImportanceChip importance="high" />
          </div>
          <div className="cell">
            <small>strong, medium, weak</small>
            <div className="row">
              <StrengthBars strength="strong" />
              <StrengthBars strength="medium" />
              <StrengthBars strength="weak" />
            </div>
          </div>
        </Section>
        <Section title="Icon button">
          {(["rest", "hover", "focus", "disabled", "selected"] as const).map((state) => (
            <Cell key={state} state={state}>
              <div className="row">
                <IconButton
                  label="Pin"
                  icon={<Pin aria-hidden />}
                  disabled={state === "disabled"}
                  pressed={state === "selected" ? true : undefined}
                />
                <IconButton
                  tiny
                  label="Remove"
                  icon={<Trash2 aria-hidden />}
                  disabled={state === "disabled"}
                />
              </div>
            </Cell>
          ))}
        </Section>
        <Section title="Reveal group">
          {(["rest", "hover", "focus"] as const).map((state) => (
            <Cell key={state} state={state} target={state === "hover" ? ".demo-row" : "button"}>
              <RevealGroup
                className="demo-row inset-focus"
                controls={
                  <>
                    <IconButton tiny label="Rename" icon={<Pencil aria-hidden />} />
                    <IconButton tiny label="Remove" icon={<Trash2 aria-hidden />} />
                  </>
                }
              >
                <span className="grow ellipsis">A row with a long topic name in it</span>
              </RevealGroup>
            </Cell>
          ))}
        </Section>
        <Section title="Menu">
          <div className="cell">
            <small>button</small>
            <Menu label="Actions" items={ITEMS} />
          </div>
          <div className="cell">
            <small>disabled</small>
            <Menu label="Actions" items={ITEMS} disabled />
          </div>
          <div className="cell">
            <small>at a point</small>
            <button
              type="button"
              className="soft-button small"
              onClick={(e) => {
                e.currentTarget.focus();
                setMenu(true);
              }}
            >
              Open a context menu
            </button>
            {menu && (
              <MenuList label="Row" items={ITEMS} at={{ x: 500, y: 300 }} onClose={() => setMenu(false)} />
            )}
          </div>
        </Section>
        <Section title="Side panel and peek">
          <div className="demo-panes grow">
            <SidePanel title="Connections" onClose={noop}>
              <p className="muted">A panel beside the view, with its own scrolling.</p>
            </SidePanel>
            <div className="stack grow">
              <button type="button" className="soft-button small" onClick={() => setPeek(true)}>
                Open the peek
              </button>
              <p className="muted">
                The view under the peek. Its text goes on behind the panel so the fill can be judged.
              </p>
            </div>
            {peek && (
              <SidePanel title="Spaced repetition" overlay onClose={() => setPeek(false)}>
                <p>The item opened beside the view. Escape or the button closes it.</p>
              </SidePanel>
            )}
          </div>
        </Section>
        <Section title="Empty state">
          <Cell state="rest">
            <div className="demo-box card">
              <EmptyState action={{ ...ACTION, primary: true }}>
                Sources you add, and the ideas in them, appear here.
              </EmptyState>
            </div>
          </Cell>
          <Cell state="focus">
            <div className="demo-box card">
              <EmptyState action={{ label: "New note", onClick: noop }}>
                Notes you write appear here.
              </EmptyState>
            </div>
          </Cell>
          <Cell state="disabled">
            <div className="demo-box card">
              <EmptyState action={{ ...ACTION, primary: true, disabled: true }}>
                Sources you add appear here.
              </EmptyState>
            </div>
          </Cell>
        </Section>
        <Section title="Loading">
          {(["rows", "text", "cards"] as const).map((shape) => (
            <div key={shape} className="cell">
              <small>{shape}</small>
              <div className="demo-box card">
                <LoadingRows shape={shape} rows={shape === "cards" ? 2 : 4} />
              </div>
            </div>
          ))}
        </Section>
        <Section title="Error">
          {(["rest", "hover", "focus"] as const).map((state) => (
            <Cell key={state} state={state}>
              <div className="demo-box card">
                <ErrorState
                  title="This note could not be opened."
                  reason="Another program is using the file."
                  actions={[
                    { label: "Try again", onClick: noop },
                    { label: "Open in source mode", onClick: noop },
                  ]}
                />
              </div>
            </Cell>
          ))}
        </Section>
      </main>
    </div>
  );
}

createRoot(document.getElementById("root") as HTMLElement).render(
  <StrictMode>
    <Gallery />
  </StrictMode>,
);
