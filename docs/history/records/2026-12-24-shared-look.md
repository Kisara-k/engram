---
id: 2026-12-24-shared-look
title: The look comes from the shared library theme-kit
date: 2026-12-24
kind: decision
summary: theme-kit 4.0.0 draws every control and holds the look; light mode exists; the old Appearance setting was taken over once and stays settable from outside.
tags: [ui, theme, settings, theme-kit]
decided-by: agent
related: [2026-12-22-visual-review-fixes, 2026-12-22-debug-builds-are-dev-profiles]
---

# The look comes from the shared library theme-kit

## Context
Engram had its own tokens, controls and three appearance values (`base_tint`, `accent`, `solid`), and
only a dark theme. The move is approved by the owner as a whole: "Then take these into the library and
make the changes in the other applications as well." (2026-12-24). The choices below are the agent's.

## Decision
| What | Before | Now | Why |
|---|---|---|---|
| Settings, Appearance | Two colours and "solid panels" among the other settings | A part of its own beside General and Models, with the kit's whole panel | The panel is long, and the same in every application |
| Where the look is kept | `appearance` in `settings.json` | `appearance.toml`; the old values are taken over once and removed from `settings.json` | One store, watched and shared by format |
| Assistant and Franziska | Write `appearance` | Same three fields and same History entry; only the fields that differ go into the store | Their contract stays; other settings are not lost |
| Changes made in the panel | Recorded in History | Not recorded; the panel has Reset and presets | The panel talks to the kit's store directly |
| Light mode | None | Every colour of Engram's own has a light value; a test compares the two lists | The mode is a setting now |
| Selects, segmented controls, colour, date, time, slider, toasts, tooltips | Drawn by the browser or by Engram | The kit's | One set of controls |
| Menus, dialogs, free text with suggestions, decimal numbers, progress bar, toasts with an action | Engram's | Engram's, on the kit's tokens | The kit has no counterpart |
| Table and Cards, note modes | Icons with words | Words | The kit's bar takes words |
| Graph, "Around last note" | Always shown | Only once a note was opened | The kit's bar has no disabled choice |
| Dialogs | Inside the pane that opened them | On the page | A pane with a blurred background kept the dialog and its scrim inside itself |
| Names on the rail as tooltips | Always | Only where the rail shows icons alone | The themed tooltip repeated the label and covered the next row |
| Window | Shown by Tauri, fixed dark background | Created hidden, painted in the look's colour, then shown | No dark flash in light mode |

`base` sits below the kit's layer in the cascade, so that resets never beat a control.

## Alternatives considered
- Keep Engram's controls and take only the colours: every setting for corners, borders and animations
  would have to be built a second time.
- Rebase the unmerged branch `design/look-and-feel` first: it restyles the same sheets with a token
  set of its own, which this move replaces. It is left untouched.
- Record the panel's changes in History too: needs a second write path beside the kit's store.

## Evidence
Dev build on the sample folder with a profile of its own, dark and light, corners 0 and 20, borders 0
and 100, transparency on and off: every rail entry, an idea, a source, a note, a board with its menu,
the graph and its panel, Add a source, a review with made-up data, Settings, dialogs, menus, toasts.
Contrast at the default colours, on window, panel, field and menu surfaces: text at least 5.4:1 in
dark and 5.5:1 in light, tags 7.0 and 5.7, the primary button 11.4 and 4.5, code 10.3 and 5.8. An old
`settings.json` with `solid: true` became `transparency = "off"`.

## Consequences
- `src/theme-kit` and `src-tauri/crates/theme_kit` are copies: change the library, then copy.
- A style rule outside `base` and `app` fails `presentation.test.ts`, as does a duration, colour or
  size that is not a token.
- The shared Models page draws browser dropdowns; `models.css` restyles them until agent-kit uses the
  kit.
