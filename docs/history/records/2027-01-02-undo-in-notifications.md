---
id: 2027-01-02-undo-in-notifications
title: What one click changes offers Undo in its notification
date: 2027-01-02
kind: decision
summary: Notifications come from theme-kit 5.15.0; twelve more actions offer Undo there, and deleting a note no longer asks first. What is left without Undo, and why.
tags: [ui, theme-kit, history, undo]
decided-by: agent
related: [2026-12-22-track-and-undo, 2027-01-01-kit-parts-replace-own]
---

# What one click changes offers Undo in its notification

## Context
The owner asked for Undo in every app where it is reasonable and stays simple, in one look if possible. Which
actions get it was left to the agent.

## Decision
| What | Before | Now | Why |
|---|---|---|---|
| Notifications | Engram's own stack | The kit's `toast` and `<Toasts>` | The kit has a button by any name now |
| Undo in lists of changes | Engram's own buttons | The kit's `<UndoButton>` | One look |
| Deleting a note | Asked first, no Undo | At once, with Undo | Undo covers it |
| Restoring a version, linking a mention, updating a kept briefing, looking again at a decision, how it turned out, Later | No Undo | Undo | Each is one request in the history and answers with its number |
| Dropping a step, Seen and Less like this, removing a kind, a type of source or a colour group | No Undo | Undo | One click, easily a mistake |
| Discarding a review | Final | Undo opens it again with every idea as it was | The ideas cost a reading by the model |
| Accepted tidying in Health | "Show and undo" | "Show" and Undo | One step less |

An Undo goes through the history where the change is in it. It keeps what was written since, and opens History
to choose where both touched the same passage. Linking a mention is a change of its own (`note_change`): as a plain save it would join
what was typed just before, and Undo would take that too.

Left without Undo: erasing from the history (final on purpose); renaming, states of a step and other fields (the field
itself takes it back; History has them too); moving the second brain and the access of agents (settings with a control of
their own); stopping a request (it can be tried again).

## Consequences
Errors stay until dismissed, and a notification with a button closes after 8 seconds instead of 12: the kit's times.
After Undo of a deleted note its copy stays in `.trash`, as before.
