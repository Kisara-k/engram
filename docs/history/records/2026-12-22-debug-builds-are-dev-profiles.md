---
id: 2026-12-22-debug-builds-are-dev-profiles
title: A debug build is always a dev profile
date: 2026-12-22
kind: decision
summary: Debug builds append .dev to their identifier and never use the real shared folder; a walk identifier without .dev had used the owner's.
tags: [profiles, safety, dev]
decided-by: agent
---

# A debug build is always a dev profile

## Context
The dev profile was decided by the identifier's `.dev` suffix alone. A walk that passed an identifier
of its own without it ran a debug build against the real `%APPDATA%\Agentic` and registered as
`engram`.

## Decision
`lib.rs` appends `.dev` to a debug build's identifier when it lacks it, and a dev profile never takes
the real shared folder, even when the environment names it. The agent chose this.

## Alternatives considered
Documenting that every walk identifier must end in `.dev`: it is the rule that was already missed.

## Evidence
Verified: `a_debug_build_never_takes_the_owners_shared_folder_or_name` passes; a walk started as
`studio.engram.desktop.walk5` ran as `walk5.dev`, registered `engram.dev`, and the files under the real
shared folder kept their times.

## Consequences
A debug build cannot be run as the owner's profile. Provider keys are still shared between profiles.
