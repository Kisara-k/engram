---
status: active
milestone: M8
updated: 2026-12-29
---

# The improved version, on a branch of its own

State: built and in `main` since 2026-12-29, without the extraction rules that lowered the notes
([record](../history/records/2026-12-29-improved-version-into-main.md)). What follows was the plan. All twelve streams are merged into `feat/improved`. What
was built differently, what is weak and what was not tried is in the
[record](../history/records/2026-12-29-exploratory-improved-version.md).

The owner asked for research into similar apps and their users' complaints, for everything highly
useful found to be built in parallel, and for the result on a separate branch and build, to compare
with the existing app and decide. Nothing here is merged into `main` without them. What was chosen
and how it works are the agent's choices.

## What the research says
Reports of five research passes, 2026-12-29. Read pages are marked (read), search extracts (extract).

- Notes are kept and never used; people quit when upkeep becomes the work (Obsidian forum 115302,
  Hacker News 46826277 and 44402470; read).
- Search ranks badly (Obsidian forum 5933, 173 likes), the reading place is lost (962, 281 likes), topics
  cannot be changed in bulk (567, 814 likes; 4395, 652), links do not say why (6994, 826 likes) (read).
- Answers claim a source lacks what it contains, or add outside facts (Google AI forum 126857,
  khoj 1540; read). Supporting quotes are unreliable: 10.6% mismatched in a 2026 study of Elicit (read).
- Queues with counts and overdue marks drive people off (Anki forum 70487, Readwise accounts; read).
  Recall and spacing work best of all learning techniques (Dunlosky 2013; read). A plan of the form
  "when X, I will Y" gets done more often (Gollwitzer and Sheeran, d = 0.65; extract).
- Suggestions at the wrong moment are ignored: 6% of 4,576 were opened (Rhodes, Margin Notes; read).
- Approving everything one by one decays into a rubber stamp (extract).

## Rules for every stream
- Nothing nags: no counts of what is due, no red dates, no streaks, no Windows notification except the
  one for finished work. At most three things offered at once, each with why. Ignoring is free.
- What the AI says shows its basis; what is missing is said. AI text is never counted as evidence.
- Files stay plain Markdown that Obsidian reads; every write goes through the change log and can be undone.
- Works without a model wherever a model is not essential.

## Shared interfaces, fixed
| What | Where | Written by | Read by |
|---|---|---|---|
| Place `{ at: "decisions", path?, question? }`, rail entry | store, Stage, Rail | base | S10 |
| Reading places | `src/core/reading.ts` | S5 | S4 (Continue reading) |
| `RememberCard`, `KeepInMind` | `features/remember/` | S11 | Home; S11 mounts `KeepInMind` on the idea page |
| `DecisionsDue`, `DecisionsView` | `features/decide/` | S10 | Home, Stage |
| `AtHand`, `LocalGraph` | `features/athand/`, `features/graph/LocalGraph.tsx` | S12, S7 | ConnectionsPanel |
| Property `superseded_by: "[[Newer idea]]"` on an idea | note | S7 | S4, S6, S11, S12: not offered, ranked last |
| Section `## In my words` on an idea | note | S3 (review), S7 (page) | S8 (column and filter), S1 (preferred in answers) |
| Decision: a note in `Notes/` with `decision: open` or `made`, `look_back: YYYY-MM-DD` | note | S10 | S10 |
| Step: `(planned, mine)` as before; "when" of a step is its text: `When <situation>, I will <step>` | note | S4 | S12 |

## Streams
| Id | Stream | Owns |
|---|---|---|
| S1 | Talking with Engram: follow-ups, honest streamed answers, keeping an answer | `features/assistant`, `ai/ask.rs`, `ai/assistant.rs`, `engine/{ask,requests}.rs`, `requests/` |
| S2 | Better extraction: checked quotes, calibrated importance, coverage, look deeper, depth | `ai/source.rs`, `ai/kinds.rs`, `engine/{source,upkeep}.rs` |
| S3 | Faster review: keyboard, doubtful first, what a note gains, own words | `features/review`, `engine/review_preview.rs` |
| S4 | Home and acting: today, planned steps, did it work, continue reading, revisit with a reason | `features/{home,actions}`, `lines.rs`, `engine/{entries,learned}.rs`, `knowledge::revisit` |
| S5 | Reading: highlight to idea, ideas beside the text, the place kept | `features/reader`, `features/pages/source`, `core/reading.ts`, `engine/highlight.rs` |
| S6 | Finding and moving: ranking, typos, why it matched, forward, shortcuts | `app/{find,Palette,App}`, `engine/query.rs`, search in `index.rs`, navigation in `store.ts` |
| S7 | Connections: reasons, disagreements, superseded ideas, small graph | `features/{pages,graph}`, `ConnectionsPanel`, `engine/ties.rs` |
| S8 | Many at once: selection, bulk changes, topics merged and nested, support and own words | `features/{collections,tags}`, `collections.rs`, `engine/{query,tags,bulk}.rs` |
| S9 | Capture: small window by shortcut, tray, one notification, web address, Send to | `lib.rs`, `features/{capture,ingest}`, `ai/readers/address.rs`, `features/settings` |
| S10 | Deciding from what is known | `features/decide`, `engine/decide.rs`, `ai/decide.rs` |
| S11 | Remembering without debt | `features/remember`, `engine/remember.rs`, `ai/remember.rs` |
| S12 | At hand while writing, and what several sources say together | `features/{athand,briefing}`, `engine/{athand,briefing}.rs` |

Left out, with why: YouTube transcripts (each change of the site breaks them), word-by-word authorship
(origin is known per note and step already), a second server for other AI tools (the connection for
Franziska exists), editing embedded text in place, a whole-library graph.

## Integration
- [x] Twelve streams merged.
- [x] Unit tests of the merged branch pass (2026-12-29: `cargo test --lib`, `pnpm test`).
- [x] Type check, lint, format and clippy on the final state.
- [ ] Walked in the app (AC74): most of it, in a development build; the record lists the rest.
- [x] Release build made.
- [ ] Compared by the owner.

Each stream has a branch `improved/sN` from the base commit. They are merged into `feat/improved` as they
finish, checked together, walked in the app, and built there with
`pnpm tauri build --no-bundle --config src-tauri/tauri.improved.conf.json`. That build has its own
identifier ending in `.dev`, so it keeps its settings, history and registration apart from the owner's.
