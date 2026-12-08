# Security notes

What the app touches outside its own process, and the rules that keep that safe.

- **Model provider.** Note and source text is sent only to the address set in Settings
  (`src-tauri/src/ai/provider.rs` is the only code that makes the request). Nothing is sent when no
  provider is set. There is no telemetry.
- **API key.** Stored in Windows Credential Manager through `keyring` (service `engram`; the dev
  profile uses `engram.dev`). It is never written to `settings.json`, never returned to the UI (the
  UI only learns whether one is stored) and never logged. `cargo test settings_` asserts the file
  holds no key.
- **Vault paths.** Every note path from the UI is vault-relative, normalized and refused when it
  leaves the vault, including through a link (`vault.rs`; `cargo test path_`).
- **Source text is data.** Model output can only become proposals the user reviews; titles are
  sanitized to file names, and the apply step never overwrites an existing note.
- **Rendered Markdown.** Raw HTML in notes is not rendered. External links open in the system browser.
- **Agents working in this repository** must not read or type a real provider key. Use the stub
  provider in tests and a local stand-in server for runtime walks (see `docs/DEVELOPMENT.md`).
