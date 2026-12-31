---
id: 2027-01-01-kit-parts-replace-own
title: Parts Engram had of its own come from theme-kit 5.13.0
date: 2027-01-01
kind: decision
summary: Window buttons, notices, search fields, keys, dots and one-line text are the kit's; what stays Engram's own, and why.
tags: [ui, theme-kit]
decided-by: agent
related: [2026-12-24-library-values, 2026-12-27-density-text-size-and-zoom]
---

# Parts Engram had of its own come from theme-kit 5.13.0

## Context
The owner asked to move all apps to the current kit and left to the agent what stays in each app.

## Decision
| What | Before | Now | Why |
|---|---|---|---|
| Panes | `.glass`, a copy of the card with a blur | `card flush`; `.glass` is only the blur, on what lies over content | One panel surface; a blur over the plain backdrop shows nothing |
| Banners, load errors, the board's messages | Own boxes, a bare icon and text | `.notice` | One look for what stays true until it is dealt with |
| Dot of a kind | 7px, centred on both lines | The kit's 8px, level with the first line | The same in every app and at every text size |
| Text beside a dropdown (Action steps) | 3px above its text | Level (`--app-gap-control-line`) | Found by the kit's layout check |
| Notifications | Closed under the pointer; no Undo from Appearance | Stay under the pointer or focus; the kit's Undo shows | The kit answers every change of the look with an Undo |

Own on purpose: the empty state, skeletons, pills, the rail, notifications whose action is not Undo (the kit has no other), and
key names in the board's menus as quiet text.

## Consequences
Panels no longer have a blur, so `isolation: isolate` keeps what is stacked inside them under what lies over them.
Without Undo in their notification, for want of a request number in the answer: moving a note to the trash, restoring an
earlier version, linking a mention, adding to a kept briefing or a decision, and what came of a decision. History takes all of them back.
