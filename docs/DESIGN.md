# Design

Visual direction and tokens for the UI. The values live in `src/design/app.css`; this file says what
they are for. Behaviour requirements are in [SPEC.md](SPEC.md).

## Direction
Reference-grounded: the owner named the standalone `image-translate` project as the look to follow,
and its page stylesheet was read and its tokens copied. No other products were captured.

- Dark, tinted glass. One deep green-charcoal backdrop with soft radial light, and frosted panels
  (`.glass`: translucent fill, 16px blur, hairline border, soft shadow, faint top sheen) floating on it.
- The reference's subtle hairline borders are kept on glass panels and inputs.
- One accent (mint) used for the primary action, selection, links and the idea note type.
- Working-tool density: 13px text, 28 to 32px controls, panels separated by 12px gaps.
- The window draws its own title bar (no system frame); the top bar is the drag region.

## Tokens (on `.workspace`)
| Role | Token | Default |
|---|---|---|
| Backdrop tint, user-adjustable | `--base-tint` | `#1e3a30` |
| Accent, user-adjustable | `--accent-choice` | `#5fd3a8` |
| Derived accent for text and focus | `--accent` | accent mixed 40% into white |
| Selected and primary fill | `--accent-fill` | accent mixed 32% into `#141c18` |
| Text, secondary, tertiary | `--text`, `--muted`, `--faint` | `#f3f6f4`, `#b4bcb7`, `#8b948f` |
| Borders | `--line`, `--line-soft` | white at 13% and 7% |
| Control fills | `--control`, `--hover`, `--pressed` | white at 4%, 8%, 14% |
| Surfaces | `--shell`, `--glass-fill`, `--card`, `--well` | derived from the tint |
| Status | `--danger`, `--warn` | `#ffb9c6`, `#f5d08a` |
| Radii | `--radius`, `--radius-s` | 17px panels, 10px controls |
| Note types | `--kind-idea`, `--kind-source`, `--kind-concept`, `--kind-journal`, `--kind-note`, `--kind-missing` | accent, amber, violet, blue, grey, dim grey |
| Fonts | UI: Segoe UI Variable Text; code and the editor: `--mono` (Cascadia Code) | |

Both adjustable colours and a "solid panels" switch are in Settings. `prefers-reduced-transparency`
and the switch replace the glass fill with the opaque `--shell`; `prefers-reduced-motion` removes
animation.

## Components
- Buttons: `primary-button` (one per view), `soft-button` (secondary), `quiet-button` (utility),
  `icon-button`. Hover and pressed states are fills, not outlines.
- Fields: shaded `--well` fill with one even border; the accent border marks focus.
- Chips for tags, types and note references; `segmented` for two or three exclusive choices.
- Note type is always shown as a coloured dot with the same colour in lists, chips and the graph.
- Dialogs and quick find sit on a dark scrim, close with Escape and return focus to the opener.

## Not covered
No light theme. No mobile or touch layout; below 1100px the connections panel is hidden.
