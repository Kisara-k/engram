---
id: 2026-12-29-improved-version-into-main
title: The improved version comes into main without its extraction rules
date: 2026-12-29
kind: decision
summary: The owner took the writing guidelines and every feature that does no harm into main; four extraction rules that lowered the notes in blind comparisons stay on feat/improved only.
tags: [improved-version, scope, ingest, topics, importance, writing]
decided-by: owner
related: [2026-12-29-exploratory-improved-version, 2026-12-23-writing-guidelines-default, 2026-12-29-any-source-one-form]
---

# The improved version comes into main without its extraction rules

## Context
The owner compared `main` with `feat/improved`. One document (a ChatGPT answer of 1,500 words) was
added six times and an Emerson essay three times with each version, on Claude Opus 5.6 and an empty
library; Claude Opus 5.6 then compared the results in pairs, in both orders, without knowing which was which.

| Compared | Document (12) | Essay (6) |
|---|---|---|
| `main` : `feat/improved` | 8 : 4 | 3 : 3 |
| `main` : `main` with the writing guidelines | 2 : 10 | 1 : 4, one tie |
| `feat/improved` : `main` with the writing guidelines | 0 : 12 | 3 : 3 |

## Decision
The owner: "if some features were detrimental, leave them in the other branch for now", and what is
not detrimental goes into `main`, naming decisions, asking, reading, web pages, remembering and connecting ideas.
Which rules count as detrimental is the agent's reading of the comparison. Left out of `main`:

- Limiting new topics and filing all ideas again under fewer (`ai::weigh`).
- "High" for the best third over all batches; the model says high or low again, at most about half.
- The changed instructions for steps, evidence, quotes, topics and reasons.
- Dropping steps Engram drew itself and evidence that did not fit its kind.

Also changed by the agent: an idea is no longer under "Needs a look" only because its topic is new,
which marked every idea in a small library.

Checks that only label stay: a step whose words are not in the source is Engram's, and doubt is shown.

## Alternatives considered
- `feat/improved` with these rules loosened: 9 : 2 (one tie) against `main` on the document, but
  2 : 10 against `main` with the guidelines.
- Only the writing guidelines, without the features: the owner wanted the features.

## Consequences
- Almost every idea gets a topic of its own (13 to 15 for the 13 or 14 ideas of the essay). How that
  grows in a large library was not tested.
- Two texts and one judge of the same model family: small differences mean little.
- `feat/improved` is an ancestor of `main` now. Merging it again brings nothing; to try the rules
  again, take them from commit 6012047.
- The weak points and open risks of the
  [exploratory version](2026-12-29-exploratory-improved-version.md) hold for `main` now. The owner has been
  told of web pages, capture, notifications and running on after closing; they did not say that they
  accept these risks, so they stay open.
