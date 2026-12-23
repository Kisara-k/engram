---
status: active
milestone: M6
updated: 2026-12-23
---

# M6: knowledge from sources

Covers S16 to S19, R42 to R50 and AC50 to AC58 of [../SPEC.md](../SPEC.md). The owner started the
work on 2026-12-23 ("Implement all the high value items in this application"); the wording of each
requirement is the agent's. Why: [the research](../history/records/2026-12-23-what-makes-a-second-brain-useful.md),
[the four scenarios against the code](../history/records/2026-12-23-four-scenarios-against-the-code.md),
[the direction](../history/records/2026-12-23-knowledge-from-sources-direction.md). Written against
`1541581`. This is the list of what is missing and the order to build it in; tasks get their
`owns`, done-when and verify lines when the owner has agreed to the requirements.

## What is missing, by value
Value is judged against the owner's four scenarios first, the research second.

| # | Missing | Requirement | Scenarios it unblocks | Evidence for it | Size |
|---|---|---|---|---|---|
| 1 | A known idea gains the new source instead of being dropped ("covered" writes nothing today) | R44 | S18 | Owner's words; knowledge is lost today | small |
| 2 | Library of raw sources apart from knowledge, original kept, reading copy, own search scope | R42 | S16, S17, S18 | Practice of every tool studied; decay without sources; trust | medium |
| 3 | Idea, example and action step point to their passage | R43 | S16, S17, S18 | Same; lets a later model read the source again | medium |
| 4 | Matching by meaning over a catalogue of all ideas; no embeddings | R44 | S18, S19 | Catalogue fits the prompt at this size; a model tells same claim from same subject | medium |
| 5 | Topics shown to the model, reused first, new ones proposed in the review | R45 | S16, S18 | Blind tagging sprawls; one place per item is what people use | small to medium |
| 6 | Action steps as items: origin, state, passage, list and rank per topic | R46 | S17, S19 | Owner's definition; if-then plans (strong); tracking (none, so kept light) | large |
| 7 | Reading by kind: conversation by turn, journal and notes in place, text with PDF, chosen sections | R47 | S16, S17, S18 | Owner's scenarios; no outside evidence on quality | medium |
| 8 | Briefing for a topic or question; rephrased search | R48 | S19 | Needs 4 and 6 | medium |
| 9 | Upkeep on request: same ideas, same topics, stale steps | R49 | all, over time | Upkeep is the main reported reason for giving up | small after 4 and 5 |

Also found, small, fixed along the way: a section under 20 words is dropped; `importance` and tags
do not change on an enriched idea; the review cannot edit tags, concepts or the quote or add a
connection; the Assistant rewords the owner's instruction before extraction; words inside a pasted
source can skip the review; the reading order of ideas on a source page is not stored.

## Weighed and left out
| Candidate | Why not now |
|---|---|
| Embeddings for matching and search | No measured need at this size; a model to bundle and an index to keep. Trigger in the direction record |
| Related notes by meaning beside every note, passive resurfacing | No evidence of use; needs embeddings |
| A topic tree built and split by the model | No evidence for any rule; upkeep risk. Subtopics only as proposals |
| Flashcards, spaced repetition | Supported for learning, outside the scenarios, out of scope in SPEC |
| Action steps as a kind of note | Many small files; lines in the idea note keep it whole. Revisit in design if lists get slow or awkward |
| Goals or projects as a kind | Would give ranking by intent; a larger decision the owner has not asked for. Open |
| Web clipper, more collection layouts | Do not serve the scenarios |

## Order
1. Gap 1 on today's pipeline (stops loss at once).
2. Gaps 2 and 3 together: the library, the reading copy, passage links; move today's
   `Sources/text` into it with a recorded, undoable step.
3. Gaps 4 and 5: catalogue matching and topics in the prompt, both shown in the review.
4. Gap 6: action steps as items. The consequential design; review it independently before building.
5. Gap 7, then gap 8, then gap 9.
Checkpoints after 2, 4 and 5: full check, one walk on the sample folder with a sample conversation,
journal entry and two chapters that share an idea.

## Design
Settled by the agent on 2026-12-23; the independent design check may change it.

### What is extracted
| Kind | Is | Lives |
|---|---|---|
| Insight | a claim worth keeping, in plain words | an idea note (`Ideas/`) |
| Action step | a concrete step or recommendation, optionally with when and where | a line under `## Action steps` of its idea |
| Evidence | support for one idea: study, figure, example, quote, reference | a line under `## Evidence` of its idea |
| Concept | a named notion or definition several ideas share | a concept note, as today |
| Open question | a question the source raises and leaves open | proposed as a question note, off unless the instruction asks |
Not extracted as kinds of their own: stories (they are examples), summaries of chapters (the source
page has one), the author's opinions about other people.

### The library
- `Library/<source name>.md`: the reading copy, `type: source-text`, with `source`, `original`
  (file name when kept), `kind`, `sha256` of the text. Body: headings as in the source, one
  paragraph per block, every block ending in a block id (`^p1`, `^p2`, ...) given once; for a
  conversation each turn is a block that starts with the speaker in bold. For a PDF with known
  pages a quiet page mark precedes the first block of a page.
- `Library/files/<source name>.<ext>`: the original file, copied unchanged.
- The reading copy is written once and never edited by Engram; a hand edit is noticed by the hash
  and shown on the source page, links are kept.
- Today's `Sources/text/*` moves to `Library/` with block ids added, as one recorded, undoable step
  offered on Health; old links keep resolving by name.
- The index keeps library texts out of `linkable`, the graph, collections and the default search
  (as `source-text` is today) and offers them as a search scope "Library".

### Passages
A passage link is a wikilink to a block of the reading copy: `[[<reading copy>#^p12|passage]]`.
The model returns a verbatim quote for each idea, action step and piece of evidence; code finds
the block: exact match, then with whitespace, quotes and dashes normalised, then the longest
common run above a threshold inside one block. Not found: the item is kept, marked unverified in
the review, and written without a link.

### Lines in an idea note
All are plain list lines; trailing parts are optional and a hand-written line without them is valid.
```
## Sources
- [[Source A]] [[Source A (text)#^p12|passage]]
- [[Source B]] [[Source B (text)#^p40|passage]]

## Evidence
- Study: Roediger and Karpicke (2006) found that ... [[Source A (text)#^p14|passage]]
- Figure: 80% of ... [[...|passage]]
- Example: ... [[...|passage]]
- Quote: "..." (Name) [[...|passage]]
- Reference: *Title*, Author [[...|passage]]

## Action steps
- Block one hour a week for X, when Y. (planned; from the source) [[...|passage]] ^a1
```
State is one of suggested (default, may be left out), planned, done, dropped; origin is one of
"from the source", "from Engram", "mine" (default for a line typed by hand). The block id `^aN`
identifies the step and is given when the step is first written or first changed through Engram.
`## Sources` replaces the single `- Source:` line under `## Connections`; the old line is still
read. The number of sources is the number of distinct notes under `## Sources`.

### Matching
The comparison step gets a catalogue: every idea as `name | one line` (the first sentence of its
text), cut to a budget of 60,000 tokens by keeping all titles and dropping the one-liners of the
least related first (by the keyword score used today). Its answer per idea: `new`, `add_to`
(detail for an existing idea), `same` (the existing idea says it: add source, passage and evidence;
replaces `covered`), or `related` (link only, when unsure). The reason is shown in the review.

### Topics
The extraction prompt carries the topic tree with counts. Each idea returns `topic` (one, existing
where it fits) and `tags` (0 to 2 more); a new topic comes with a reason and is shown in the review.

### Reading by kind
The kind (book, article, transcript, conversation, journal, note) is detected from the file and the
text, can be changed in Add a source, and selects a part of the prompt. A conversation is split
into turns by the labels of common exports ("You said:", "ChatGPT said:", "User:", "Assistant:",
"Human:", role headings); each idea returns `stance`: stated by the owner, suggested and accepted,
suggested only, rejected. Extraction in place takes an existing note as the source without copying
it: the note itself is the reading copy, block ids are not added to it, and passages link to the
note (to its heading when one encloses the quote).

### Engine and interfaces
New engine operations, each usable by the UI, the Assistant and the connection: `actions_list`
(scope: all, topic, source; filters; ranked with reasons), `action_set` (state, text, when),
`evidence_list`, `library_search`, `briefing` (topic or question), `upkeep_propose` and
`upkeep_apply`, `extract_from_note`. The Assistant gets matching tools.

## Changes from the independent design check (2026-12-23)
These override the Design section above where they differ. The check read the code and ran
nothing; all thirteen findings are accepted.

1. **Reading copy is named `Library/<name> (text).md`**, never the bare source name: a bare name
   would win link resolution over `Sources/<name>.md` (`index.rs` tie-break by depth, then name).
2. **The original file gets a write target of its own** in the recorded write path: path and hash
   are recorded, not bytes; undo moves the file to `.trash`, redo moves it back; rollback of a
   failed save covers it.
3. **The catalogue feeds one shortlist request, not the judge.** All new ideas of the request and
   the catalogue go in once; out come up to 8 existing names per idea and groups of new ideas that
   say the same (joined before judging). The shortlist is merged with the keyword hits, and the
   existing judge keeps its excerpts. The budget is per preset; when the shortlist fails, keyword
   hits are used and the review says so.
4. **Action-step line**: `- Text (planned, from the source) [[...|passage]]`. The parentheses are
   read only when every word in them is of the fixed vocabulary; otherwise they are text. No origin
   means "not stated", no state means suggested. When and where stay in the text. No block id: a
   step is addressed by path, line number and the expected line text, and a mismatch is refused. No
   checkboxes.
5. **No `## Sources` heading.** A further source is a line under `## Connections`:
   `- Source: [[Study]] ([[Study (text)#^p12|Chapter 3, p. 41]])`, which the parser already reads.
   Support is the count of distinct `Source` targets plus the `source` property.
6. **Quotes never guess.** Paragraphs are numbered in the prompt; the model returns number and
   quote; only an exact or normalised match counts (Unicode form, quotes, dashes, whitespace,
   Markdown marks, hyphens at line ends), first in the claimed block, then in the passage; several
   matches without the claimed one, or none, is unverified. A quote may span two neighbouring
   blocks and links the first. One pure function computes blocks for review and saving.
7. **Exclusions are fixed first**: library text is filtered inside the search query (not after the
   limit), kept out of topics and counts, and never rewritten by a rename of a note or a topic.
8. **The full extracted text is stored the first time** a source is added, whatever sections are
   read; a later chapter reuses it when the hash matches; different text is a further reading copy.
   A source page can have several.
9. **Three places, no `related`**: `new`, `add_to`, `covered` (the stored name stays; it now means
   "the existing idea gains the source, the passage and the evidence"). Old saved reviews still
   load. The tick rule, "tick all" and the save all include `covered`. A skipped review saves them
   too (agent's choice: they only add and are undone with the request).
10. **Ideas of an in-place source** are found through `Source` lines for journal entries and notes,
    and the entry itself is never offered as the place for an idea.
11. **Block ids by block type**: on their own line after a table or a code fence; none inside.
12. **Added detail goes under the note's own headings** (`## Action steps`, `## Evidence`), never a
    second heading inside an appended block; every heading of that name is read.
13. **Gaps closed**: evidence (R50) is built with action steps; text plus PDF is one source with
    the text as reading copy, the PDF as original, and no page claims; the briefing's shape is
    ideas, steps (with rank and reasons), planned and done, open questions, contradictions,
    evidence by kind, each with idea and source.

Also taken: no move of `Sources/text` (kind comes from `type`; old texts stay where they are); the
hash recognises a source added again; one list operation for steps and evidence; a live test of
about 20 labelled pairs (same, near miss, opposite) reported apart from the scripted tests.

Build order (each stage ends with the full check): exclusions and line formats with parser tests;
`covered` gains the source; library, originals, blocks, quotes; shortlist, then topics; evidence
and steps (extraction, review, lists, state changes); conversations and reading in place;
briefing, then upkeep.

## Risks open, none accepted by the owner
A model can take a rejected idea in a conversation for an accepted one. A wrong "also supported by"
attaches a source to the wrong idea and has to be noticed to be undone. The catalogue raises model
use per source. Books kept in full stay on this machine; their copyright was not looked into.
