// Transient messages, bottom right, in the kit's look. The app's own come first; they may carry an
// action by any name, such as "Open", where the kit's messages (used by its settings panel) know Undo only.
import { AlertTriangle, Check, Info, X } from "lucide-react";
import { type ReactNode, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { type Toast, useStore } from "../core/store";
import {
  currentToasts,
  dismissToast,
  holdToasts,
  subscribeToasts,
  type ToastKind,
  undoToast,
} from "../theme-kit/ui/toast";

const ICONS = { success: Check, info: Info, error: AlertTriangle };

function Message(props: {
  text: string;
  kind: ToastKind;
  leaving?: boolean;
  onDismiss: () => void;
  children?: ReactNode;
}) {
  const Icon = ICONS[props.kind];
  return (
    <div
      className="toast"
      data-kind={props.kind}
      data-leaving={props.leaving || undefined}
      role={props.kind === "error" ? "alert" : "status"}
    >
      <Icon className="toast-icon" aria-hidden />
      <span className="toast-text">{props.text}</span>
      {props.children}
      <button type="button" className="btn ghost icon small" aria-label="Dismiss" onClick={props.onDismiss}>
        <X aria-hidden />
      </button>
    </div>
  );
}

/** One of the app's own. It closes by itself, but not while the pointer or the keyboard is on the stack. */
function Own({ toast: t, held }: { toast: Toast; held: boolean }) {
  const dismiss = useStore((s) => s.dismiss);
  useEffect(() => {
    if (held) return;
    const timer = window.setTimeout(() => dismiss(t.id), t.action ? 12000 : t.tone === "error" ? 9000 : 4200);
    return () => window.clearTimeout(timer);
  }, [dismiss, t, held]);
  return (
    <Message text={t.text} kind={t.tone === "ok" ? "success" : t.tone} onDismiss={() => dismiss(t.id)}>
      {t.action && (
        <button
          type="button"
          className="btn small"
          onClick={() => {
            dismiss(t.id);
            t.action?.run();
          }}
        >
          {t.action.label}
        </button>
      )}
    </Message>
  );
}

export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  const kit = useSyncExternalStore(subscribeToasts, currentToasts);
  const stack = useRef<HTMLDivElement>(null);
  const count = toasts.length + kit.length;
  const any = count > 0;
  const [held, setHeld] = useState(false);
  const hold = (on: boolean) => {
    setHeld(on);
    holdToasts(on);
  };
  // One that closes under the pointer or with the focus does not report either as gone.
  const [last, setLast] = useState(count);
  if (count !== last) {
    setLast(count);
    if (count < last) setHeld(false);
  }
  // In the top layer, which the kit's style for the stack expects.
  useLayoutEffect(() => {
    if (any) stack.current?.showPopover();
    else stack.current?.hidePopover();
  }, [any]);
  return (
    <div
      ref={stack}
      popover="manual"
      className="toasts"
      role="region"
      aria-label="Notifications"
      onPointerEnter={() => hold(true)}
      onPointerLeave={() => hold(false)}
      onFocus={() => hold(true)}
      onBlur={() => hold(false)}
    >
      {toasts.map((t) => (
        <Own key={t.id} toast={t} held={held} />
      ))}
      {kit.map((t) => (
        <Message
          key={`kit${t.id}`}
          text={t.text}
          kind={t.kind}
          leaving={t.leaving}
          onDismiss={() => dismissToast(t.id)}
        >
          {t.undo && (
            <button
              type="button"
              className="btn small"
              disabled={t.leaving}
              onClick={() => void undoToast(t)}
            >
              Undo
            </button>
          )}
        </Message>
      ))}
    </div>
  );
}
