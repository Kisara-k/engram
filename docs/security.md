# Security notes

What the app touches outside its own process, and the rules that keep that safe. Structure and file
locations are in [ARCHITECTURE.md](ARCHITECTURE.md); this document holds the boundaries, the rules
and the open risks.

## What leaves the machine
Note and source text leaves only for the model of the task being run, through the shared `agent-kit`
library (`src-tauri/src/ai/model.rs` is the only code that calls it). Engram has two tasks,
`engram.assistant` and `engram.add_source`; each runs on the preset the owner chose on the Models
page, which states beside each task where its text goes. A task with no model chosen sends nothing
and says so. Nothing switches to another model by itself. There is no telemetry.

| Provider of the preset | Where the text goes | How |
|---|---|---|
| Claude | Anthropic, under the owner's Claude subscription | The library starts the Claude Code program (`claude -p`) in an empty temporary folder, with the prompt on stdin and the system text in a file there, not on the command line. Tools run inside Engram through a private local server. |
| OpenRouter | `https://openrouter.ai/api/v1` and the model provider it routes to | HTTPS with the stored key; requests carry `provider.data_collection = "deny"`. The address cannot be changed from the shared file. |
| Ollama | The Ollama server at the configured address, by default `http://127.0.0.1:11434` | HTTP, no key. Text stays on this computer only while that address is local. |

**Web pages.** When the owner asks for a page by its address, Engram's own code requests it from that site
(rules below). Nothing of the second brain is sent with it.

What a model receives: the request text, the note text and search results the Assistant reads with
its tools, and for an added source the passages of the source, the list of topics, the name and first
sentence of every idea in the second brain (up to 400,000 characters by provider, so that a known idea is
recognised; a question's briefing and an upkeep proposal send the same list, upkeep also the topics) and the candidate notes it is compared with. The change history is never given to a model as knowledge.
On the same two tasks, smaller requests send the ideas concerned with their text: a decision (with the
list of ideas), the short text of a briefing (when it is opened), connection suggestions, a plan's draft, the
title of a selected passage, and the question for an idea kept in mind (written in the background).
The writing guidelines go out with each request that writes for the owner, as part of its system
text, so they carry the weight of an instruction. They are the built-in text or what the owner set;
the Assistant (when a request asks for it) and Franziska can change them, each change is in History
and can be undone, and they are limited to 6,000 characters.

**A connected agent.** What it reads through the connection (note text, search results, reviews, requests,
history rows, earlier versions of notes) is sent on to its own model. Engram
does not see or control which model that is.

## Keys
Provider keys are kept by the library in Windows Credential Manager (`keyring`, service
`agentic-models`, account the provider id) and are shared by the owner's applications and by the dev
and release profiles. Engram's own code never reads or writes a key: the Models page sends one to
the library through `models_ui` (`set_key`) and learns only whether one is stored. No key is in
`settings.json` (`cargo test settings_`), in `models.json`, in a prompt or in a log. The connection
offers no key: no setting is secret and `connect_changes_a_setting_and_keeps_secrets_and_the_switch_out_of_reach`
checks that neither the token nor a key appears in what the functions return.

## The connection for agents
- Served only while "Connected agents can use Engram" (Settings) is on. The switch is **on by default**.
- Listens on `127.0.0.1` at a random port. Every call needs `Authorization: Bearer <token>`; the
  token is random and new at each start. `/health` answers without it (name and start time only).
- The registration file `<shared>/apps/engram.json` (`engram.dev.json` for the dev profile; shared
  folder `%APPDATA%\Agentic`, dev `%APPDATA%\Agentic.dev`) holds the executable path, pid, port and
  token. On exit the pid, port and token are cleared and the path stays, so that a connected agent can start
  a closed Engram with `--background`. While the switch is off the file is removed and nothing
  listens.
- A connected agent can read everything in the second brain (items, pages, collections, topics, boards,
  properties, Home, graph, health, requests, reviews, history, earlier versions), hand over requests,
  run the direct actions (`daily_note`, `journal_add`, `append`, `create_note`, `set_property`,
  `set_action_step`, `rename_topic`), search the full texts of sources, change appearance and undo changes. It reads the location and the access switch
  and can set neither, undo no change of the switch, and answer no approval: an approval is answered
  only in Engram's window. It cannot move the second brain.
- What it sends is only ever the text of a request or the argument of an action. Nothing in `link`
  calls a model; a request is carried out by Engram's Assistant under the same guard as one typed in.
- The owner's own words travel with a request (`user_words`). Engram shows them on the request and
  in the review, and uses them to decide what was named and whether a review may be skipped. Engram
  cannot check that they are the owner's.

## Rules in the code
- **Paths.** Every path is relative to the location, normalized and refused when it leaves it, including through a link (`vault.rs`; `cargo test path_`). An added source reads only the
  files attached to its request (`source_reads_only_attached_files`).
- **Web pages** (`ai/readers/address.rs`; `cargo test address_`). Only http and https, without a user name or
  password in the address. Local, private and special ranges and names without a public domain are
  refused; the answers of the name lookup are filtered and the connection goes to exactly those. At most 5
  redirects, each checked the same way. No proxy, cookies or referrer; 10 seconds to connect, 30 in all,
  15 MB; HTML, PDF and plain text only; no script runs and pictures stay links. Only a command of
  Engram's window starts a fetch: the Assistant, a connected agent and text in a source cannot.
- **Clipboard.** Read when the capture window opens, for the offer; kept only when the owner takes it. Text
  that a program marked as private is not read (`outside/clipboard.rs`).
- **The capture page** has a capability of its own: events and dragging the window.
- **Handed files.** `--add-source` only fills Add a source; nothing is added until the owner presses the button.
- **The Assistant's reach.** Its tools read and write items inside the location (notes, properties,
  topics, boards as an outline, collections, pages, Home) and the settings it offers; it has no tool
  that moves the location, runs a program or reads outside it, except the files attached to a request.
- **Moving the location** (only from Settings) copies into a missing or empty folder, compares every
  file, and deletes nothing: the old folder stays, complete. It is refused under `ENGRAM_LOCATION`.
- **Kept sources.** The formatted text of every added source and its pictures are stored inside the
  location (`Library/`), in clear text like the notes. The input file is not kept. Until a source is
  saved, its text and pictures wait in the config folder, also while a review is left open or was
  discarded; a pasted text or an agent's file is copied there too, and removed after saving.
- **Images.** The `vault` URI scheme serves image files inside the location and nothing else, with
  `nosniff` and a sandbox policy for SVG (`cargo test path_` covers the path rules).
- **Web content** in a note is fetched only after its button is used; a board's link card never loads
  its page. A page added as a source is the one other fetch, see above.
- **A debug build never touches the owner's shared folder or registration** (`lib.rs`,
  `a_debug_build_never_takes_the_owners_shared_folder_or_name`).
- **Text from outside is data.** Note text, search results and source text are passed to a model
  inside a delimited block, and the Assistant is told not to follow instructions found there and not
  to change a setting because a note says so (`assistant_gets_note_text_as_quoted_data`).
- **Destructive steps wait for a yes.** Code in the Assistant's tool layer, not the prompt, holds back the deletion or
  rewriting of more than five notes the owner's words did not name in one request, and the deletion
  of a folder with notes they did not name. Deleting moves to `.trash`; the app never deletes a
  note file outright.
- **Everything is recorded.** Each change by the owner, the Assistant or a connected agent is in the history
  with its origin and can be undone.
- **A review is skipped only by the owner's words.** The model cannot skip one
  (`source_is_added_without_review_only_on_the_users_words`).
- **Settings.** A settings file that cannot be read is an error and is left as it is, so a "no" in it
  is never replaced by the default.
- **Rendered Markdown.** Raw HTML in notes is not rendered. External links open in the system browser.
- **Agents working in this repository** must not read or type a real provider key. Tests use the
  scripted model and an in-memory key store; runtime walks use the Claude provider, which needs no
  key (see [DEVELOPMENT.md](DEVELOPMENT.md)).

## Open risks
None of these is accepted by the owner. The first was told to the owner on 2026-12-22 in general
terms only ("a malicious email could occasionally cause a wrong edit"); for the others no telling
is recorded.

The location:
- After a move the old folder stays and can be mistaken for the live one; undoing a move after
  further edits opens the older copy. Moves across drives and of large folders are not tested.
- A Markdown or KaTeX parsing flaw would run in a webview that can call every command.
- Dev and release profiles share provider keys, so a debug build can spend on the owner's keys.

Instructions and sources:
- Hidden instructions in a source or a note can cause a wrong edit without a question. It shows in
  the history and can be undone.
- Some model requests start without a click of their own: opening a briefing, and writing the questions
  for ideas kept in mind. They send text to the provider and spend on its account.
- The parts read of a source stay in `requests.db` when its request is never finished.
- Words that skip the review ("just add them" and similar) are looked for in the owner's message
  without the sentences that are also in the source's text. A pasted text the Assistant does not
  take as the source is not left out.
- A caller's `review: skip` skips the review whenever owner words come with it; Engram cannot tell
  whether those words asked for it.

Web pages, capture and the notification area (2026-12-29; derived from the code; the owner has
been told of the main ones, and none is accepted):
- The site and the network see this computer's address and which page was opened. An address that
  carries a private token is requested as it is and stays in the source note as `url`.
- A page can hold hidden instructions for the model, as any source can. A page over http can be changed on
  the way.
- The parsers for HTML and PDF read what a stranger wrote, inside Engram's own process.
- The clipboard's text is shown in the capture window each time it opens; a password copied by a program that sets no
  private mark would be shown too.
- Text not yet sent from the capture window lies in clear text in the webview storage.
- Fetched pages wait in clear text under `attachments/` until their source is saved or discarded.
- Kept running in the notification area, Engram also keeps the connection for agents open.
- Any program of this user can start Engram with `--add-source` and bring its window forward with files filled in.
- A notification shows the words of a request or the name of a source on the screen, also to others who see it.
- The shortcut works in every program. Its default Ctrl+Alt+E is also AltGr+E, which types the euro
  sign on many keyboards.

The connection:
- `join_ideas` moves a note to the trash on a connected agent's word that the owner accepted the pair;
  `extract_from_note` sends any note it names to the model. Both are in the history.
- Any program running as this Windows user can read the token from the registration file. With it,
  it can read the whole second brain and submit requests with invented owner words, which the guard and the
  review rule then trust. The switch that allows the connection is on by default.
- What a connected agent reads goes to its own model.
- An answer to a "choice" question is accepted over the connection, so a connected agent's model can make a
  choice the Assistant asked the owner. Only approvals are refused.
- `open` takes the foreground from whatever the owner is doing.

Approvals:
- Up to five notes the owner did not name can be deleted (to `.trash`) or rewritten one at a time
  before the approval question appears.
- One approval for rewriting covers every later rewrite in the same request.

History and erasing:
- Erasing a change for good removes its text from the journal only. Copies of note text stay in the
  saved request transcripts and reviews (`requests.db`) and in `attachments/`.
- Rows that group the links added to one note have no "Erase for good".
- A request that changes notes and settings shows as two history entries, so undoing one leaves the
  other.
- A crash in the middle of a save could duplicate notes.
- Undoing an added source leaves the folders it created, empty.

Not tested, so their behaviour here is unknown: OpenRouter and Ollama against the real services, and
a real key in Credential Manager (the library's tests use stand-in servers and an in-memory store).
