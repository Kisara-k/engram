// Transient messages, bottom right, in the kit's look. The app's own come first; they may carry an
// action, which the kit's messages (used by its settings panel) do not.
import { AlertTriangle, Check, Info, X } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef, useSyncExternalStore } from "react";
import { useStore } from "../core/store";
import { currentToasts, dismissToast, subscribeToasts, type ToastKind } from "../theme-kit/ui/toast";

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

export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  const dismiss = useStore((s) => s.dismiss);
  const kit = useSyncExternalStore(subscribeToasts, currentToasts);
  const stack = useRef<HTMLDivElement>(null);
  const any = toasts.length + kit.length > 0;
  // In the top layer, which the kit's style for the stack expects.
  useLayoutEffect(() => {
    if (any) stack.current?.showPopover();
    else stack.current?.hidePopover();
  }, [any]);
  return (
    <div ref={stack} popover="manual" className="toasts" role="region" aria-label="Notifications">
      {toasts.map((t) => (
        <Message
          key={t.id}
          text={t.text}
          kind={t.tone === "ok" ? "success" : t.tone}
          onDismiss={() => dismiss(t.id)}
        >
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
      ))}
      {kit.map((t) => (
        <Message
          key={`kit${t.id}`}
          text={t.text}
          kind={t.kind}
          leaving={t.leaving}
          onDismiss={() => dismissToast(t.id)}
        />
      ))}
    </div>
  );
}
