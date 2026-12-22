// A canvas file as a board. The shell mounts it and wires `load` and `save` to the engine.
import { ReactFlowProvider } from "@xyflow/react";
import "@xyflow/react/dist/base.css";
import "./canvas.css";
import { CanvasSurface, type CanvasViewProps } from "./surface/CanvasSurface";

export type { CanvasHandle, CanvasViewProps } from "./surface/CanvasSurface";
export type { NotePreview } from "./surface/cards";
export type { CanvasIO } from "./surface/session";
export type { CanvasSources } from "./tools/types";

export function CanvasView(props: CanvasViewProps) {
  // A new path is a new canvas: its own session, undo steps and viewport.
  return (
    <ReactFlowProvider key={props.path}>
      <CanvasSurface {...props} />
    </ReactFlowProvider>
  );
}
