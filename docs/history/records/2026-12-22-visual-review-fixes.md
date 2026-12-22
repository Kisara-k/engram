---
id: 2026-12-22-visual-review-fixes
title: What the independent visual review changed, and what was rejected
date: 2026-12-22
kind: decision
summary: The review's 17 findings and polish items were fixed against DESIGN.md; the React Flow mark, the rail tooltip, richer board cards and two weights stay as they were.
tags: [design, ui, review]
decided-by: agent
related: [2026-12-22-presentation-led-by-need]
---

# What the independent visual review changed, and what was rejected

## Context
An independent reviewer judged 149 screenshots of the dev build and reported one blocker, sixteen
further findings and a list of polish items. Where a finding and [DESIGN.md](../../DESIGN.md)
disagreed, DESIGN.md was followed.

## Decision
The blocker and findings 2 to 17 were fixed. Rejected or done differently, all the agent's choice:

- The "React Flow" mark on boards stays. The library is MIT, but its documentation
  (reactflow.dev/learn/troubleshooting/remove-attribution, read 2026-12-22) makes removing the mark
  a benefit of the paid Pro subscription.
- The rail tooltip at 860x560 stays beside its icon: DESIGN.md requires the name on hover and focus.
- Board cards in Boards still show name and date: a board has no other properties, and a preview
  would be a new feature.
- Card names, group headings and Health headings stay medium: DESIGN.md gives titles that weight.
- Home shows its empty block when nothing was learned and nothing waits, even if ideas to revisit or
  open questions exist: DESIGN.md defines the empty state by what was learned. A waiting review hides it.
- Source mode was measured at weight 400; its heavier look is the monospace face.
- In Models the task table is moved first by CSS order, so keyboard focus still follows the
  library's order. Changing that needs a change in the shared `agent-kit` library.

## Consequences
The empty board and the empty Graph now use the same empty state as every other view. The unused
`Empty` component was removed.
