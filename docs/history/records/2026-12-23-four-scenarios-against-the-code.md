---
id: 2026-12-23-four-scenarios-against-the-code
title: The owner's four scenarios against the code: what works and what is missing
date: 2026-12-23
kind: finding
summary: The code at 1541581 read against a pasted chat, a journal entry, a chapter with PDF and a topic question: what works, what falls short.
tags: [source, actions, topics, retrieval, gap]
related: [2026-12-23-what-makes-a-second-brain-useful, 2026-12-23-knowledge-from-sources-direction]
commits: [1541581]
---

# The owner's four scenarios against the code: what works and what is missing

## Context
On 2026-12-23 the owner gave four scenarios (SPEC S16 to S19) and asked how each is handled, how
much instruction it needs and what is missing. An action item in their words "is not a to-do, but
some specific action steps or actionable recommendations the source has directly stated, or the
second brain itself, or I personally have identified and extracted and connected to a source or
idea". The code was read, not run; file references are under `src-tauri/src/`.

## Evidence

### How a source is added today (verified by reading)
- One input: pasted text or one file (`txt md srt vtt html epub pdf`); text and a file together are
  not taken (`ai/assistant.rs` `add_source`, `src/features/ingest/AddSourceView.tsx`).
- Sections split at headings; a section under 20 words is dropped; chunks of 20,000 characters
  (`ai/readers.rs`). All sections are read; choosing sections (R9) is not built.
- Extraction per chunk (`ai/source.rs` `EXTRACT`): summary; per idea a claim title, explanation,
  examples, actions, one quote, 1 to 4 free tags, 1 to 4 concepts. The model sees up to 150 existing
  concept names and no existing topics. The kind of source (book, transcript) is stored and is in
  neither prompt.
- Comparison (`JUDGE`, `engine/source.rs`): per idea a keyword query over up to 24 terms returns 8
  candidate notes with 600 characters each; the model sets importance (high or low), rank, and
  place: new, add to, or covered, with typed connections.
- Written: `Sources/<name>.md` (`type: source`), the extracted text in `Sources/text/<name>
  (text).md` (`type: source-text`, kept out of the graph and out of matching), ideas in `Ideas/`,
  concepts in `Concepts/`. An idea names its source note; nothing points to the passage. The
  original file is not kept. Page numbers are not kept.
- "Covered" writes nothing: no second source on the existing idea, no entry under the new source.
  "Add to" appends a block to the existing note, adds a second source line and lists the note under
  the new source; its `importance` and tags stay as they were.
- Action steps are `- ` lines under `## Action steps` in the idea note. Nothing indexes, lists,
  ranks or marks them, and there is no difference between recommended, planned and done.
- Topics are the tags on notes. A subtopic exists only where a tag is written with a slash; the
  extraction is told to write flat tags, so it never makes one.
- A question goes to the Assistant, which searches by keywords (FTS5, title weighted), reads notes
  and answers with the notes it used. No search by meaning, no weighting by importance or strength.

### Per scenario
| Scenario | Works | Falls short |
|---|---|---|
| S16 pasted chat about online business | Extraction steered by the instruction; review; undo | No speakers: the owner's conclusions, the assistant's suggestions and rejected ideas are mixed. The Assistant rewords the instruction on the way. Pasting into the instruction box makes the model retype the text. A paste containing "just add it" skips the review. Topics are invented without seeing existing ones |
| S17 journal entry kept raw | The entry is not changed | No extraction in place: the workaround copies the entry as a source, and ideas link to the copy. Actions already taken are not a thing. Short blocks are dropped. The entry itself can be picked as the place to append an idea |
| S18 book chapter, text and PDF | Ideas with examples and steps, importance, typed connections with strength, enrichment by "add to", undo of everything | Text and PDF together not taken; the chapter cannot be found in the PDF; PDF not kept; no pages. "Covered" loses the link to the book. Matching is by words, so the same idea worded differently is duplicated. Nothing finds or merges duplicates later |
| S19 "most useful about making a YouTube video" | An answer citing notes | Notes that do not contain the words are missed. Action steps can only be gathered by opening idea notes one by one. Plans and what was done are nowhere |

### Instruction needed today
One sentence plus the review in S16 and S18, with action steps only when the instruction asks (the
default instruction does). S17 and S19 cannot be reached by instruction alone.

## Consequences
The gaps, grouped: (1) the raw source is not a first-class, citable thing and ideas do not point
into it; (2) an idea already known is dropped instead of gaining the source; (3) matching and
answering work on words and on 8 candidates; (4) topics are invented blind and flat; (5) action
steps are not items; (6) no extraction in place, no speakers in a chat; (7) PDF handling. The
choices made from these and from the research are in `2026-12-23-knowledge-from-sources-direction`;
requirements R42 to R49 in SPEC.md; work in `plans/m6-knowledge-from-sources.md`.
