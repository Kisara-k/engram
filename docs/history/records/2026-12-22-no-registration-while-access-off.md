---
id: 2026-12-22-no-registration-while-access-off
title: No registration file while Franziska's access is switched off
date: 2026-12-22
kind: decision
summary: Switching "Franziska can use Engram" off stops the server and deletes the registration file, so she finds nothing; the switch is on by default.
tags: [franziska, connection]
decided-by: agent
related: [2026-12-22-assistant-does-the-work]
commits: [2d348be, 7f63959]
---

# No registration file while Franziska's access is switched off

## Context
The shared library keeps the registration file after a server stops, with pid, port and token
cleared, so that a closed application can be found and started. In the walk with Franziska, with
the switch off she still found the registration, tried to start an Engram that was already running,
and reported a start timeout.

This record was written after the fact, on 2026-12-22, from the code, the commit messages and the
report of the live walk. The alternatives below are those the writer can name; except where a
source is given, they are not a record of what was weighed when the choice was made.

## Decision
The agent chose: while the switch is off, Engram stops the server and removes
`<shared>/apps/<name>.json` itself; switching it on registers again. Closing Engram with the switch
on keeps the file, as the library intends. The switch is a setting that only Engram's window
changes: the connection lists it read only and refuses an undo that would change it. The agent also
chose the default: on.

## Alternatives considered
- Keeping the file and answering "not allowed": she would still start or look for an Engram that
  will not answer her.
- A marker in the registration saying access is off: a change to the library's frozen format for one
  application's switch.

## Evidence
Verified in the code at `3e6674f`: `link/mod.rs` (`sync`, `unregister`), `settings.rs` (default
`franziska_access: true`). Test: `connect_needs_the_token_and_the_switch`. Reported: observed in the
live walk of 2026-12-22 after `7f63959`.

## Consequences
ARCHITECTURE D11. With the switch off Franziska cannot start Engram either. Open risk, not accepted
by the owner: the default is on, and any program running as this Windows user can read the token
from the file (`docs/security.md`).
