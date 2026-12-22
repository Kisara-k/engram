---
id: 2026-12-22-one-tracked-location
title: The second brain has one location, and everything in it is tracked
date: 2026-12-22
kind: decision
summary: The owner asked for one single, tracked, unified location for the second brain; several vaults and switching between them go.
tags: [scope, second-brain, storage, history]
decided-by: owner
owner-words: "So it should have one single tracked unified second brain location." (2026-12-22)
related: [2026-12-22-second-brain-not-vault-management, 2026-12-22-one-location-how, 2026-12-22-track-and-undo, 2026-12-22-requests-saved-per-app]
commits: [db34404]
---

# The second brain has one location, and everything in it is tracked

## Context
At `db34404` Engram creates vaults, opens any folder as one, keeps a list of recent ones and
switches between them (SPEC R1). The owner's correction of the M5 scope
([2026-12-22-second-brain-not-vault-management](2026-12-22-second-brain-not-vault-management.md))
went on with the words quoted above.

## Decision
The owner's: there is one second brain in one location, unified and tracked.

"Tracked" was already decided by the owner
([2026-12-22-track-and-undo](2026-12-22-track-and-undo.md)): every change by the owner, the
Assistant or Franziska is in History and can be undone. How the one location is set, kept, moved
and what happens to the vault code and data is the agent's choice, in
[2026-12-22-one-location-how](2026-12-22-one-location-how.md).

## Alternatives considered
- Several vaults with one marked as the main one: not open, the owner said one single location.

## Evidence
Verified at `db34404`: `Settings { recent_vaults, last_vault, vault_parent }`, the commands
`vault_open`, `vault_create`, `vault_close`.

## Consequences
SPEC R1 is refined to one location; AC42 and AC46 check it. The part of
`2026-12-22-requests-saved-per-app` about requests of another vault waiting for it loses its use:
there is no other vault.
