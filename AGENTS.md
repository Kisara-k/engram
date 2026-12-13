# engram

Local-first second brain: an Obsidian-compatible Markdown vault manager with link graph, search and AI ingestion of sources into linked notes (Tauri, React, Rust).

<!-- Maintainer notes (block comments are not loaded into Claude's context):
     - Always-loaded core budget: 500 estimated tokens (this file, its imports, unconditional
       .claude/rules files). Without a checker, keep this file under about 1,400 characters.
     - Only facts that matter for nearly every task belong here. Path-specific constraints go in
       .claude/rules/<topic>.md with `paths:` frontmatter, procedures in skills, knowledge in docs/.
     - When the first conditional rule exists, add this bullet under "Read on demand":
       - Path-scoped constraints: `.claude/rules/*.md` (each file's `paths:` frontmatter says where it applies). Read the matching file before editing those paths. -->

## Commands
From the repository root; each must work on a clean checkout.
- Install: `pnpm install`
- Run: `pnpm app:dev`; release: `pnpm app:build`
- Lint/format: `pnpm lint`, `pnpm format`, `pnpm rust:clippy`
- Test: `pnpm test`, `pnpm rust:test`
- Verify (whole check set; scope to the change): `pnpm verify`

## Rules
- Requirements only in `docs/SPEC.md`, design only in `docs/ARCHITECTURE.md`, look in `docs/DESIGN.md`; link, don't restate.
- Meaningful change: follow `docs/DEVELOPMENT.md` (instruction edits: merge, don't append; budget check before committing). Over 3 substantive files: plan first; broad surveys: delegate read-only exploration.
- Done means the check ran; report command and result. Label claims verified, reported, proposed or unknown.
- Commit locally without asking. With a remote, push finished, verified work (ordinary pushes only); force, delete or mirror pushes need approval.
- Record decisions in `docs/history/`. Update `docs/HANDOFF.md` before stopping; on resuming, read it and confirm `git status`.
- Never type a real provider key (`docs/security.md`). `src/core/api.ts` mirrors `src-tauri/src/commands.rs`; change both together.

## Read on demand
- `docs/README.md` maps every document, including the plan.
