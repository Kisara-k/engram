---
id: 2026-12-22-canvas-on-xyflow
title: The canvas surface uses React Flow under a model of our own
date: 2026-12-22
kind: decision
summary: Canvas drawing and interaction use @xyflow/react 13 (MIT); the JSON Canvas model, operations and undo are plain TypeScript without it.
tags: [canvas, dependencies]
decided-by: agent
related: [2026-12-22-canvas-and-views-as-obsidian-files]
commits: [fbdaa60]
---

# The canvas surface uses React Flow under a model of our own

## Context
The canvas needs pan, zoom, box selection, moving and resizing cards, connections attached to card
sides with arrows and labels, snapping, and keyboard access, over a file format (JSON Canvas 1.0)
that must stay free of library-specific fields.

## Decision
The agent chose `@xyflow/react` 13.1.0 (MIT) for the surface only. The model (types, lossless load
and save, align, distribute, arrange, grouping by geometry, snapping maths, undo and redo) is plain
TypeScript in `src/features/canvas/model` and is tested without a DOM; the surface maps it to
React Flow's nodes and edges and back. Reason: the workspace rule to prefer maintained tools over
custom systems, and that the interaction layer is the part most costly to write and test here.

## Alternatives considered
- Hand-built with DOM, SVG and CSS transforms: full control and no dependency, but pan and zoom,
  selection, resizing, edge routing, hit testing and accessibility would all be new code.
- tldraw: its own licence with a watermark unless licensed, and its own document model.
- Excalidraw: a drawing tool with its own format.

## Evidence
Verified on 2026-12-22: version and licence from the npm registry; on reactflow.dev (version 13) the
props `snapToGrid`, `snapGrid`, `fitView`, `selectionOnDrag`, `panOnScroll`, `panOnDrag`, `minZoom`,
`maxZoom`, `onlyRenderVisibleElements`, `nodesDraggable`, `connectionMode`, `deleteKeyCode` and the
`<NodeResizer />` component. Not verified: behaviour with several hundred cards that render Markdown.

## Consequences
Snapping to other cards, align and distribute, undo and PNG export are written here. React Flow's
groups are parents while JSON Canvas groups are plain rectangles, so membership is worked out from
geometry in the model. If the library does not fit, only `canvas/surface` is replaced.
