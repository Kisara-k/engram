---
id: 2026-12-27-density-text-size-and-zoom
title: Density, font, text size and zoom come from theme-kit
date: 2026-12-27
kind: decision
summary: theme-kit 5.2.0; the window zooms natively, titles use the kit's roles, quiet labels stay as they were, the graph follows the pixel ratio.
tags: [ui, theme-kit, settings, graph]
decided-by: agent
related: [2026-12-24-library-values, 2026-12-24-shared-look, 2026-12-22-presentation-led-by-need]
---

# Density, font, text size and zoom come from theme-kit

## Context
The owner asked for these settings in every app that uses theme-kit, zoom through the web view's own. How
Engram takes them is the agent's choice.

## Decision
| What | Before | Now | Why |
|---|---|---|---|
| Zoom | None | `set_zoom` where the window gets its background (`commands/theme.rs`) | One place, called at the start and on every change |
| Titles of views, Home, first run | 15 or 23px, medium | `--ui-title-page`, 22px semibold | One title style in all apps |
| Dialog titles | 17px medium | 17px semibold, the kit's | The kit now sets a weight; replaces that point of 2026-12-24-library-values |
| Titles of cards and settings groups | 13px medium | `--ui-title-card`, 13px semibold | The same |
| Code font | `--app-font-mono`, Cascadia Code first | `--ui-font-mono`, Cascadia Mono first | One font for code in all apps |
| Top bar | 48px | 48px, compact 40px | Fixed height |
| Icons, list numbers, board handles and grips | Sized by spacing steps | Sizes of their own, the same as before | They would shrink with the density |
| Graph | Fitted once, resolution read when its page size changed | Fitted again until moved by hand; watches its size in device pixels | Sharp and in place after a zoom |
| Labels over lists in Briefing, Review and the graph's panel | 8px to the right of the edge | On the edge | The one-left-edge rule |

Quiet labels over lists and side panels did not take `--ui-title-group` (11px semibold): SPEC R34 says
labels are never bold. The note title and headings in note text keep their own sizes, being content.

## Consequences
At zoom 150% the smallest window leaves 573x373 for the layout. Every view stays usable, but the graph's
status line covers a corner of its open panel. The minimum window size does not grow with the zoom.
