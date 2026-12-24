---
id: 2026-12-24-colors-with-a-meaning
title: Errors, warnings, success and information take their color from theme-kit
date: 2026-12-24
kind: decision
summary: Status colors, close button and the callouts that state one are theme-kit 5.0.0 tokens; kinds, board and code colors stay Engram's.
tags: [ui, theme-kit, colors]
decided-by: agent
related: [2026-12-24-shared-look]
---

# Errors, warnings, success and information take their color from theme-kit

## Context
The owner on fixed reds and yellows (2026-12-24): "those should be unified and editable. Don't call it red.
Instead, call it like what it's used for. ... if I think that okay, I don't really like red, I should be able to
tell you to just change the value in the that one CSS, and it's you no longer see that red thing anywhere."
theme-kit 5.0.0 holds those four colors as `--ui-danger`, `--ui-warning`, `--ui-success` and `--ui-info`.
Which color counts as which was the agent's choice.

## Decision
| What | Before | Now | Why |
|---|---|---|---|
| Status text, banners, Models page errors | `--t-danger` and the like | `--ui-danger` and the like | Renamed by the kit |
| Close button | A red of its own | `--ui-danger-fill` | One value for all apps |
| Callouts note, info, todo; success; warning; danger, failure, bug | Eight colors of their own | `--ui-info`, `--ui-success`, `--ui-warning`, `--ui-danger` | They say the same as a status |
| Callouts tip, question, example, quote; kinds; board colors; code | Engram's | Engram's | They tell things apart, or a person picks them |
| Graph colors | A probe of its own | The kit's `readColor` | Same result |
| Number in a filter | A text field | The kit's `NumberField` | It takes decimals now |
| Number property | Engram's field | Engram's field | The kit's rounds to a set number of places and reports every key; a property is saved once, exactly |
| Weight inside `label.field`, `textarea.input` | Added for the kit | Removed | The kit covers them |
| Toast stack | A fixed box | A popover, as the kit's | The kit's style shows the stack only as one; it is also above dialogs now |

## Alternatives considered
- Keeping Engram's softer callout colors: a callout would stay red after the danger color was changed.

## Consequences
- Captions above fields are medium weight, as in the other apps.
- Danger callouts share the danger color, so they are a little stronger than before.
