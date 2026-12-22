---
id: 2026-12-22-concept-note-needs-two-ideas
title: A new concept gets a note only when two saved ideas share it
date: 2026-12-22
kind: decision
summary: Adding a source creates a concept note only for a concept named by two or more of the saved ideas; existing concept notes are linked as before.
tags: [source, concepts]
decided-by: agent
related: [2026-12-08-ai-proposals-one-provider]
commits: [88105a1]
---

# A new concept gets a note only when two saved ideas share it

## Context
The first design created a concept note for every concept an idea named when the note was missing
(SPEC R11). In the live walk one source produced a concept note per idea, each repeating its idea.

This record was written after the fact, on 2026-12-22, from the code, the commit messages and the
report of the live walk. The alternatives below are those the writer can name; except where a
source is given, they are not a record of what was weighed when the choice was made.

## Decision
The agent chose: when a review is saved, a concept that has no note yet gets one only if two or more
of the saved ideas name it. A concept note that exists is linked and extended as before. Reason: a
hub with one idea in it says nothing the idea does not.

## Alternatives considered
- Asking the model for fewer concepts: it does not hold across sources and models.
- No new concept notes at all: a source that introduces a real theme would leave no hub.

## Evidence
Verified: `source_review_is_ranked_ticked_and_written_as_picked` asserts that the shared concept
gets a note and the two single ones do not. Reported: observed in the live walk of 2026-12-22.

## Consequences
ARCHITECTURE D12. SPEC R11 still reads "concept notes created when missing"; the code is narrower
than that sentence, and the requirement has not been changed with the owner.
