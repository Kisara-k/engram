---
id: 2026-12-23-extraction-on-real-chapters
title: What extraction does on real book chapters, and what two rounds changed
date: 2026-12-23
kind: finding
summary: Six chapters, a conversation and a journal entry; wrong merges and one-topic filing fell after refinement; duplicates, importance and evidence types stay weak.
tags: [m6, extraction, models, evaluation]
related: [2026-12-23-m6-second-part-choices]
commits: [bce39a5, b502364]
---

# What extraction does on real book chapters, and what two rounds changed

## Method
The dev app's own commands on a fresh location per round, driven by a script, with every ticked
idea saved without edits. Both task presets were set in a scratch shared folder to the Claude
provider, model `sonnet`, through Claude Code. Inputs, in this order: two chapters of The
Millionaire Fastlane, two of Unscripted (one as text plus its PDF), one of The 4-Hour Workweek, one
of The Unfair Advantage, a written ChatGPT-style conversation and a written journal entry. The
chapter texts have no paragraph breaks. Round 2 ran two inputs in a slightly different order
(4-Hour Workweek before the second Unscripted chapter). One reader (the agent) judged the results;
the owner has not.

## Round 1 (as built) and round 2 (after the changes)
Ideas / ticked / action steps / pieces of evidence / verified passages.

| Source | Round 1 | Round 2 |
|---|---|---|
| Fastlane, time | 9 / 6 / 9 / 2 / 18 of 18 | 9 / 6 / 11 / 2 / 12 of 12 |
| Fastlane, need | 13 / 8 / 19 / 3 / 28 of 29 | 13 / 7 / 11 / 4 / 27 of 28 |
| Unscripted, time (with PDF) | 9 / 8 / 13 / 2 / 24 of 24 | 11 / 8 / 12 / 6 / 21 of 21 |
| Unscripted, productocracy | 8 / 6 / 6 / 4 / 15 of 15 | 7 / 4 / 6 / 5 / 16 of 16 |
| 4-Hour Workweek | 8 / 6 / 11 / 4 / 22 of 23 | 8 / 5 / 10 / 4 / 18 of 19 |
| Unfair Advantage | 9 / 8 / 15 / 6 / 26 of 28 | 8 / 5 / 14 / 6 / 26 of 28 |
| Conversation | 2 / 2 / 7 / 0 / 9 of 9 | 2 / 2 / 5 / 1 / 8 of 8 |
| Journal entry | 2 / 2 / 4 / 1 / 7 of 7 | 2 / 2 / 4 / 1 / 7 of 7 |
| Total | 60 / 46 / 84 / 22 / 149 of 153 | 60 / 39 / 73 / 29 / 135 of 139 |

| Measure | Round 1 | Round 2 |
|---|---|---|
| Joined to an existing idea | 12: about 2 right, 2 arguable, 8 wrong | 3: 1 right, 1 arguable, 1 wrong |
| Same claim missed | at least 3 | about 2 (upkeep found two such pairs) |
| Distinct topics | 3, nearly all under one author's coined term | 14, plain subjects except two coined terms |
| Ideas marked high | 43 of 60 | 37 of 60 |
| Steps: from the source / from Engram / the owner's | 54 / 30 / 0 | 41 / 27 / 5 |
| Passage block length | about 3,900 characters | at most about 1,200 |

In both rounds the conversation's stances were right (one claim accepted, one the owner's own), the
refused suggestion did not appear at all (so nothing said it was left out), and the journal entry was
byte-identical afterwards. Ten passage links spot-checked per round quoted words that support their
claim; one in round 1 quoted words running on into the next block.

## What changed between the rounds
- The comparison joins only the same claim; related ideas become new ideas with a link.
- Topics are plain subjects, not an author's term, and not shared just because the source is alike.
- A long paragraph is cut at 1,200 characters, not 4,000.
- At most three steps per idea, no step twice; no two ideas with one claim; importance rarer.
- What the reader says they will do in a conversation is their planned step.
- Links never point at a source note or a journal entry.

After round 2, checked by the scripted tests only: a step the AI proposed is no longer marked the
reader's own because the idea is, and what the AI says is not evidence.

## Other checks
- Twenty labelled pairs written for it (`cargo test live_labelled_pairs -- --ignored`, sonnet):
  7 of 7 same claims joined, 7 of 7 near misses and 6 of 6 opposites kept apart, all 6 opposites
  linked as contradicting. These pairs are cleaner than real chapters.
- Haiku on the first chapter: 7 ideas, 3 ticked, 13 steps (most of them not stated in the text),
  7 figures, 2 without a quote; Sonnet gave 9, 6, 11 and 2. Haiku is usable and weaker.
- The briefing for "building a business that does not trade time for money" drew on 23 ideas and
  showed main ideas, ranked steps, the two planned and one done step of the conversation and
  journal, evidence by kind and three contradictions, one of which is no contradiction.
- Upkeep proposed two pairs of ideas; both say the same.

## Still weak
- Near duplicates within one chapter (up to about two).
- Most ideas are still marked high.
- Topics fragment (14 for 60 ideas) and two use coined terms.
- A few pieces of evidence have the wrong kind (a claim as a figure, a list as a reference, an
  unnamed speaker as a quotation).
- About a third of the steps are Engram's own wording, not the source's.
- Text without paragraph breaks gives blocks of sentences, not the author's paragraphs.
