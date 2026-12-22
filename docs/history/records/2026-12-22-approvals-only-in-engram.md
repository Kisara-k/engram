---
id: 2026-12-22-approvals-only-in-engram
title: A destructive step is held back by code and approved only in Engram's window
date: 2026-12-22
kind: decision
summary: Code, not the prompt, asks before many unnamed deletions or rewrites; the answer is taken in Engram's window and refused over the connection.
tags: [assistant, franziska, safety]
decided-by: agent
related: [2026-12-22-assistant-does-the-work]
commits: [4a0ae02, 2d348be, 67caf98]
---

# A destructive step is held back by code and approved only in Engram's window

## Context
The owner asked that clear requests are simply done: "don't just make everything as an approval
unless it is actually necessary" (2026-12-22, quoted in 2026-12-22-assistant-does-the-work). That
record leaves the rule for "destructive" to the agent. In the walk with Franziska a deletion of all
notes was asked about twice: the Assistant asked a choice question of its own, then the engine asked
for approval.

This record was written after the fact, on 2026-12-22, from the code, the commit messages and the
report of the live walk. The alternatives below are those the writer can name; except where a
source is given, they are not a record of what was weighed when the choice was made.

## Decision
The agent chose:
- The guard is code in the Assistant's tool layer, not an instruction to the model: deleting or
  rewriting more than five notes in one request that the owner's words did not name, or deleting a
  folder with notes they did not name, stops the call and asks.
- The Assistant is told not to ask for confirmations itself (`67caf98`).
- The approval is answered only in Engram's window. Over the connection the request shows as
  `needs_approval` without the question, and an answer is refused
  (`connect_answers_a_fact_but_never_an_approval`). Reason: an approval given by Franziska's model
  would be the model approving its own request. The shared library's contract says the same
  (INTERFACES.md 4.4: "Approval happens inside the app, never through these tools").

## Alternatives considered
- Asking the model to confirm destructive steps: a prompt is not a guard, and it produced the double
  question.
- Letting Franziska pass the owner's yes on: Engram cannot tell the owner's yes from her model's.

## Evidence
Verified in the code at `3e6674f`: `ai/assistant.rs` (`DESTRUCTIVE_LIMIT`, `ask_approval`),
`link/functions.rs` (`answer`). Tests: `assistant_deleting_many_unnamed_notes_waits_for_a_yes`,
`assistant_deletes_a_named_note_at_once_and_asks_at_the_sixth_unnamed`,
`assistant_asks_before_rewriting_many_notes_or_removing_a_full_folder`,
`assistant_a_no_deletes_nothing_and_is_not_asked_again`. Reported: observed in the live walk of
2026-12-22.

## Consequences
ARCHITECTURE D10. Open risks, not accepted by the owner (`docs/security.md`): up to five unnamed
notes can be deleted one at a time before the question; one approval for rewriting covers later
rewrites in the same request; an answer to a "choice" question is still accepted over the
connection.
