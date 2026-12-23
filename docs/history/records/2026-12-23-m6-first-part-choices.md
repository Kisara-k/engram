---
id: 2026-12-23-m6-first-part-choices
title: Choices made while building the first part of M6
date: 2026-12-23
kind: decision
summary: Agent's working choices for the library, known ideas, the catalogue, topics, evidence and steps.
tags: [m6, library, sources, ideas, action-steps]
decided-by: agent
related: [2026-12-23-knowledge-from-sources-direction]
commits: [c4214bf, 96c48bd, 02a949f, 062b7cb, 5730bee]
---

# Choices made while building the first part of M6

## Context
Stages 1 to 5 of the build order in `docs/plans/m6-knowledge-from-sources.md`. The owner asked for
the high value items to be implemented and did not settle these points.

## Decision
- A rename never rewrites library text. A source page also finds its copies through the source note.
- A `covered` idea is ticked whatever its importance, also when the review is skipped. The existing
  note gains the source line, further tags, a raised importance, evidence, examples and steps
  (the same words are not added twice), and keeps its main topic.
- Every attached file except Engram's own pasted-text file is kept as an original, Markdown too.
  The same text added again reuses the reading copy and the source note.
- A passage is labelled by its section title (and page), else "passage".
- The catalogue budget is one number, 200,000 characters, not one per preset as the plan says.
- Examples stay under `## Examples` and count as evidence; `## Evidence` holds the other kinds.
- A step is changed by path, line and the line as written; a line that differs is refused.

## Alternatives considered
A budget per preset needs a context size that presets do not carry. Numbering steps with block ids
was rejected by the design check already.

## Consequences
Open, none accepted by the owner: further tags accumulate on an idea each time a source enriches it;
a small local model may truncate the catalogue without saying so; the matching quality of a real
model was not measured.
