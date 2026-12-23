---
id: 2026-12-23-knowledge-from-sources-direction
title: Direction for the next milestone: a library of raw sources, ideas that point into it, action steps as items
date: 2026-12-23
kind: decision
summary: The agent's weighed proposal after research: sources in a library apart from knowledge, passage links, source added to known ideas, topics reused, actions as items, no embeddings yet.
tags: [source, library, actions, topics, retrieval, scope]
decided-by: agent
related: [2026-12-23-what-makes-a-second-brain-useful, 2026-12-23-four-scenarios-against-the-code, 2026-12-22-knowledge-kinds-and-navigation, 2026-12-22-second-brain-milestone-scope]
commits: [1541581]
---

# Direction for the next milestone: a library of raw sources, ideas that point into it, action steps as items

## Context
The owner's words of 2026-12-23, each from one message:
- On raw sources: "it should have a separate location to store the raw sources and then connect
  them. Then once it extracts the ideas for the second brain, ideas should be connected to that raw
  source. Maybe the source can be somewhat polished or formatted for display niceness." and "that
  stays somewhere else, like not part of the second brain, but also indexed, etc. as useful", with
  "this is just like a suggestion, but investigate if it's actually useful to have".
- On the same idea in two sources: "instead of creating a new entry, enrich it and connect it to
  the book instead by properly identifying the connection."
- On method: "The keyword here is investigate. So you can't just like randomly think that, okay,
  this might be good."
The words leave the choices open, so every choice below is the agent's. Evidence is in
`2026-12-23-what-makes-a-second-brain-useful` (research) and
`2026-12-23-four-scenarios-against-the-code` (the code).

## Decision
The agent proposes, for the owner to confirm or change:

1. **A library of raw sources, apart from knowledge.** Each source keeps its original file when
   there is one, and a reading copy: the extracted text, tidied (headings, paragraphs, for a chat
   one block per turn with the speaker), never changed after it is made. The library is inside the
   one location, in its own folder, so that it moves, is backed up and is undone with everything
   else; it is not a kind of knowledge: not in the graph, the collections of ideas, matching or the
   default search, and it has its own search scope. Reason: the practice of every tool studied, the
   reported decay of model-written pages without sources, and trust through seeing the original.
   Against: the text is stored twice when the owner also keeps the file elsewhere; accepted as
   small.
2. **Every idea, example and action step points to its passage.** The model returns a verbatim
   quote; code finds it in the reading copy and links the block. A quote that cannot be found is
   shown as unverified. Reason: needs no provider feature, works with structured output, and
   Engram already follows links to blocks. Pages for PDF where the reader gives them.
3. **A known idea gains the source instead of being dropped or duplicated.** "Covered" becomes
   "also supported by": the existing idea gets an evidence entry with the new source and passage,
   and is listed under the source. Enrichment only adds; the decision is recorded and undone as one
   step; when unsure the two are linked as related. The number of independent sources is shown.
   Reason: the owner's words; and nobody measures wrong merges, so merging must be additive.
4. **Matching by a catalogue, not by 8 keyword hits.** The model is shown all idea titles (claims of
   at most 12 words) with one line each, and picks candidates by meaning; keyword search remains
   the pre-filter when the catalogue is too large. For questions the Assistant rephrases the search
   and uses topics and concepts. **No embeddings now.** Reason: below about 200,000 tokens the whole
   catalogue fits, a model tells "same claim" from "same subject", and it adds no model to ship or
   index to keep. Trigger to revisit: a catalogue above about 80,000 tokens, or misses seen in use
   that rephrasing does not fix. This narrows the trigger of planned milestone M3.
5. **Topics are reused before they are invented.** The model sees the topic tree; each idea gets
   one main topic, further tags only when they add something; a new topic or subtopic is a proposal
   in the review with its reason. Near-duplicate topics are offered for merging on request. No rule
   splits a topic by size: nothing supports a threshold. Reason: one place per item and search is
   what people use; several tags are not; blind tagging sprawls.
6. **Action steps are items.** Each belongs to an idea and a passage, says who stated it (the
   source, Engram, the owner), has a state (suggested, planned, done, dropped), and may carry a
   when-and-where. They can be listed and ranked per topic, with the reasons for the rank visible
   (state, how concrete, how many sources support the idea, importance). They stay text in the idea
   note. Reason: the owner's definition; if-then plans are the one part with strong evidence;
   tracking has none, so it stays light and optional.
7. **Extraction in place and by kind of source.** A journal entry or note can be read for insights
   and stays as it is, the ideas pointing back to it; a journal yields what was done and what is
   intended as action steps with those states. A chat is read by turn: what the owner concluded,
   what was only suggested, what was rejected (kept out unless asked for). The kind of source
   reaches the prompt.
8. **A topic briefing.** For a topic or a question: the main ideas, the action steps ranked, what
   was planned or done, open questions and contradictions, each with its source.
9. **PDF**: keep the file, take text and file together, choose the chapter, keep pages.

## Alternatives considered
- Sources outside the location (in the app's own folder): unreadable by Obsidian, not moved with
  the location, a second place to back up. Rejected.
- Sources as ordinary notes among knowledge (today's `Sources/text`): half of this already; the
  text is neither citable nor apart in search. Replaced by 1 and 2.
- Embeddings for matching and search now: a model to bundle, an index to keep, no measured need at
  this size. Deferred with a trigger.
- A deep topic tree built by the model: no evidence people use it; upkeep is the main reason
  second brains are abandoned.
- Action steps as notes of their own kind: many small files and a new kind the owner did not ask
  for; lines in the idea note keep the idea whole. Open to change in design.
- Flashcards and spaced repetition: supported for learning, but outside the owner's scenarios and
  out of scope in SPEC; left there.
- Passive "resurfacing" by meaning: not supported by evidence.

## Evidence
Reported and studied: the research record. Verified by reading the code: the scenario record.
Nothing here is built or measured.

## Consequences
SPEC gains S16 to S19, R42 to R49 and AC50 to AC57 as proposals; PLAN gains M6 with
`plans/m6-knowledge-from-sources.md`. Risks that stay open and are the owner's to accept or not: a
model can mistake accepted for rejected in a chat; a wrong "also supported by" attaches a source
to the wrong idea (undoable, but it has to be noticed); a catalogue in the prompt costs more model
use per source; books stored in full are the owner's copies and stay on this machine, their
copyright was not looked into.
