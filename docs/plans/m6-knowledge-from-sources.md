---
status: proposed
milestone: M6
updated: 2026-12-23
---

# M6: knowledge from sources

Covers S16 to S19, R42 to R49 and AC50 to AC57 of [../SPEC.md](../SPEC.md), all proposed and not yet
agreed by the owner. Why: [the research](../history/records/2026-12-23-what-makes-a-second-brain-useful.md),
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

## Design questions to settle before building
- The library's folder name and shape inside the location; how Obsidian shows it.
- How an action step's origin, state and passage are written in a line of Markdown so that it reads
  plainly and survives hand edits (R2), and how a step is identified when its text changes.
- The catalogue's line per idea (title only, or title and one line), its size limit and the
  fallback to keyword pre-filtering.
- How a quote is matched to the reading copy (exact, then ignoring whitespace and punctuation), and
  what the owner sees for an unverified one.
- How a conversation's turns and speakers are recognised across exports of different tools.
- How ranking of action steps is computed and shown; no evidence supports any formula.

## Risks open, none accepted by the owner
A model can take a rejected idea in a conversation for an accepted one. A wrong "also supported by"
attaches a source to the wrong idea and has to be noticed to be undone. The catalogue raises model
use per source. Books kept in full stay on this machine; their copyright was not looked into.
