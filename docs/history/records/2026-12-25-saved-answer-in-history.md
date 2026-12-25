---
id: 2026-12-25-saved-answer-in-history
title: A saved answer is known by its history request
date: 2026-12-25
kind: decision
summary: A request keeps the history request that saved its answer; the note is read from the journal, so rename, delete and undo stay right.
tags: [assistant, requests, history]
decided-by: agent
related: [2026-12-22-requests-saved-per-app, 2026-12-22-track-and-undo]
---

# A saved answer is known by its history request

## Context
Which answers were saved lived only in the window's memory. After a reload "Save as note" was offered
again and made a second note.

## Decision
`answer_save` takes the request's id. The request keeps `answer_history_id`, as it keeps `history_id`
for its changes, and `saved_as` is worked out on each read: the note that history request created, if
it was not undone and still exists. Saving an answer that is saved already returns its note.

## Alternatives considered
- Storing the note's path: wrong after a rename, and a delete or undo would have to clear it.
- Browser storage: the same faults, and lost with the profile's web data.
- Finding the note by question or text: fails once either is edited, or a question is asked twice.

## Evidence
`cargo test assistant_answer_saved`: restart, rename, delete, both undos, saving again.

## Consequences
Answers saved before this change are not known as saved and offer "Save as note" once more. A note
renamed or moved outside Engram counts as gone.
