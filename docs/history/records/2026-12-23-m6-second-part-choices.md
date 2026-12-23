---
id: 2026-12-23-m6-second-part-choices
title: Choices made while building the second part of M6
date: 2026-12-23
kind: decision
summary: Agent's working choices for reading by kind, reading in place, the briefing, upkeep and joining two ideas.
tags: [m6, sources, briefing, upkeep, connection]
decided-by: agent
related: [2026-12-23-m6-first-part-choices, 2026-12-23-extraction-on-real-chapters]
commits: [361d278, d81ee69]
---

# Choices made while building the second part of M6

## Context
Stages 6 and 7 of the build order in `docs/plans/m6-knowledge-from-sources.md`, on the owner's
"Implement all the high value items in this application". The owner did not settle these points.

## Decision
- Reading a note or journal entry in place is carried out without an Assistant model call. Its ideas
  and steps point to the note and its heading; no source note or reading copy is written.
- Text given with one other file is one source: code, not the model, pairs them; the text is read
  and linked, the file is the original.
- A source note or journal entry never takes an idea and is never a link's target.
- Proposals the reader turned down are left out, and the review names them when the model gave them.
- A question's briefing asks the model once to pick ideas from the whole catalogue; the page is read
  again from those ideas without asking. A topic's briefing uses no model.
- Upkeep names a suggested or planned step when its idea has not changed for 90 days.
- Joining two ideas appends the other's text under its title, adds its lists and connections, points
  links to the kept one and moves the other to the trash, as one history request.
- The connection offers `briefing` (a topic), `extract_from_note` and `join_ideas`. `join_ideas`
  trusts the caller that the owner accepted the pair; this is an open risk, not accepted.
- The catalogue budget follows the preset's provider (Claude 400,000 characters, Ollama 25,000,
  else 200,000), replacing the single number of the first part.

## Consequences
The owner can change any of these; none is recorded as the owner's decision.
