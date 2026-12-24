---
id: 2026-12-24-library-values
title: Engram shows the shared library's values and its Models page unchanged
date: 2026-12-24
kind: decision
summary: App-wide restyling of theme-kit classes is gone, and agent-kit 0.2.0 draws the Models page with the kit's controls in the library's order.
tags: [ui, theme-kit, agent-kit, models]
decided-by: owner
owner-words: "Keep the library as is and consistently apply it to all applications." (2026-12-24)
related: [2026-12-24-shared-look, 2026-12-22-visual-review-fixes, 2026-12-22-presentation-led-by-need]
---

# Engram shows the shared library's values and its Models page unchanged

## Context
The rule is the owner's, as is the Models page: "give the models page the shared controls as well". Which
rules count as restyling was the agent's choice.

## Decision
| What | Before | Now | Why |
|---|---|---|---|
| Models page | Controls, headings and boxes restyled in `models.css`; Tasks first | The library's look and order; only width and place are Engram's | Same page in every app |
| Cards in Health, History, Review, Add a source | Lighter fill, small corners, 12px inside | The kit's card: panel fill, panel corners, 16px inside | `.card` was restyled in nearly every place |
| Dialog titles | 15px | 17px | The kit's size |
| Removable chip, pointer over it | A weaker fill than other chips | The kit's hover | Restyled the kit |
| Quiet delete button | Grey until hover | The kit's danger color | Restyled the kit; no screen used it |
| Badge with a dot | Gap on every badge | Space on the dot | Only the dot needs it |
| `strong` and `b` | Regular everywhere | The browser's | The reset changed the Models page; note text sets its own weight |

Kept, the agent's choices: dialog titles stay at medium weight, because the kit sets none and the owner does
not want "a dump of bold text"; a switched-on `.btn` keeps its accent tint, because the kit has no such
state; the interface text stays 13px with a 20px line; fields and dropdowns marked `quiet`.

## Alternatives considered
- Keep the lighter card fill as `--app-card-bg`: cards would differ from the other apps. It stays on the
  cards of a collection grid, which are Engram's own.

## Consequences
This replaces the point of 2026-12-22-visual-review-fixes that moved the task table first by CSS order.
