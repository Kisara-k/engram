---
id: 2026-12-22-requests-saved-per-app
title: Requests and reviews are saved in one file per profile, not per vault
date: 2026-12-22
kind: decision
summary: The queue of requests, with questions, transcripts and reviews, is `requests.db` in the app config folder; each row names its vault.
tags: [requests, storage]
decided-by: agent
related: [2026-12-22-assistant-does-the-work, 2026-12-22-track-and-undo]
commits: [4a0ae02]
---

# Requests and reviews are saved in one file per profile, not per vault

## Context
The M4 plan first placed requests, questions and reviews in `vaults/<id>/state.db`, beside each
vault's journal. When the queue was built (E3) it was put in `<config>/requests.db` instead. The
plan's dispatch record notes the change without a reason.

This record was written after the fact, on 2026-12-22, from the code, the commit messages and the
report of the live walk. The alternatives below are those the writer can name; except where a
source is given, they are not a record of what was weighed when the choice was made.

## Decision
The agent chose one queue file per profile. Each request row names the vault it belongs to; a
request of another vault waits until that vault is open
(`requests_of_another_vault_wait_for_it`). Reviews are a second table in the same file. The reason
was not written down when it was built; what the code shows is that one queue gives one order of
work across vaults and lets a request be listed and answered whichever vault is open.

## Alternatives considered
- One file per vault, as planned: a request handed over while another vault is open would have no
  place to wait.
- Keeping requests in the history journal: the code says the queue is "never in a vault or in the
  history journal" (`requests/mod.rs`) and gives no reason.

## Evidence
Verified in the code at `3e6674f`: `engine/requests.rs` opens `requests.db` in the config folder;
`requests/store.rs` creates the tables `requests` (with a `vault` column) and `reviews`.

## Consequences
ARCHITECTURE D9. Erasing a change for good in the history does not reach the copies of note text in
a request's transcript or review: an open risk, not accepted by the owner, listed in
`docs/security.md`.
