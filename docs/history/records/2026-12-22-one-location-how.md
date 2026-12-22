---
id: 2026-12-22-one-location-how
title: The location is set once, moved only from Settings, and its history follows it
date: 2026-12-22
kind: decision
summary: First run proposes a folder; Settings moves it by copy, check and switch; vault commands leave the UI; the journal stays keyed by path and is carried on a move.
tags: [second-brain, storage, settings, history, franziska]
decided-by: agent
related: [2026-12-22-one-tracked-location, 2026-12-22-track-and-undo, 2026-12-22-requests-saved-per-app, 2026-12-22-approvals-only-in-engram, 2026-12-08-tauri-markdown-vault]
commits: [db34404]
---

# The location is set once, moved only from Settings, and its history follows it

## Context
The owner asked for one single tracked location
([2026-12-22-one-tracked-location](2026-12-22-one-tracked-location.md)). At `db34404` the settings
hold `recent_vaults`, `last_vault` and `vault_parent`; each vault has its own journal at
`<config>/vaults/<hash of its path>/history.db` (`changes.rs`); `requests.db` rows name their
vault; Franziska's `describe` speaks of "a vault" and her `settings` function can set
`vault_parent`.

Verified on this machine on 2026-12-22: the release profile has never been started (no
`studio.engram.desktop` folder under `%APPDATA%`), `C:\Knowledge` does not exist, and the dev
profile's recent list holds test folders only. No knowledge of the owner is at stake in the change.

## Decision
The agent chose:
- **Set once.** On the first start Engram proposes `C:\Knowledge\Second Brain` and lets the owner
  choose another folder. An empty or new folder gets the starter folders; a folder that already
  holds Markdown files is taken as it is. After that there is no screen to open, create or switch.
- **Carry-over.** The setting `location` also reads the old key `last_vault`, so a profile that had
  a vault open keeps it as its second brain when the folder still exists. `recent_vaults` and
  `vault_parent` are no longer read or written. Folders opened earlier stay on disk untouched.
- **Move, only in Settings.** "Move" copies everything to an empty or new folder, checks the copy
  (same files, same content hashes), then switches. The old folder is left in place and named in
  the message, never deleted. The change of `location` is a History entry; undoing it switches back
  while the old folder exists. A target that holds files is refused.
- **History follows.** The journal stays where it is and keyed by the path (as `changes.rs`
  does today); a move renames the journal folder to the new key and rewrites the location named
  in waiting requests, in the same step. Journals of other folders opened earlier stay on disk,
  unused.
- **Commands.** `vault_open`, `vault_create` and `vault_close` leave the command surface; the
  engine keeps opening a folder internally. New: `brain_setup(path)` (refused once a location is
  set) and `brain_move(path)`. In debug builds only, the environment variable `ENGRAM_LOCATION`
  names the folder for that run without saving it, so walks and tests can use a sample folder.
- **Franziska.** `describe` says "the owner's second brain" and names the kinds; the setting
  `vault_parent` leaves her `settings` function and `location` is listed read-only; the message for
  a profile that is not set up says to open Engram's window. Moving is done only in Engram's window.

## Alternatives considered
- One fixed journal file for the second brain wherever it lies: rejected, dev walks point one
  profile at different sample folders and would then show the history of other files.
- Changing the location by pointing at another folder that already has notes: rejected, that is
  switching vaults under another name.
- Moving the files instead of copying: rejected, a failed move across drives can leave two halves;
  the app never deletes a file outright (N1).
- Import of the other recent folders into the one location: not needed, none holds the owner's
  knowledge.

## Evidence
Verified: the settings fields, `vault_database` in `changes.rs`, the `vault` column in
`requests/store.rs`, the lines of `link/functions.rs` that name the vault, and the state of this
machine as above. Not verified: a move across drives or of a large folder (planned test and walk).

## Consequences
SPEC R1, AC42, AC46; plan task L1. Open risks, not accepted by the owner: the old folder stays
after a move and can be mistaken for the live one; undoing a move after files changed in the new
location goes back to the older copy (the message says so); SPEC's constraint "no upgrade or import
code" is bent by the one alias for `last_vault`.
