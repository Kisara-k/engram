// Transient messages, bottom right. Errors stay longer and can be dismissed.
import { CircleAlert, CircleCheck, Info, X } from "lucide-react";
import { useStore } from "../core/store";

export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  const dismiss = useStore((s) => s.dismiss);
  return (
    <div className="toasts" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast glass ${t.tone}`} role={t.tone === "error" ? "alert" : "status"}>
          {t.tone === "error" ? (
            <CircleAlert aria-hidden />
          ) : t.tone === "ok" ? (
            <CircleCheck aria-hidden />
          ) : (
            <Info aria-hidden />
          )}
          <span className="grow">{t.text}</span>
          {t.action && (
            <button
              type="button"
              className="soft-button small"
              onClick={() => {
                dismiss(t.id);
                t.action?.run();
              }}
            >
              {t.action.label}
            </button>
          )}
          <button
            type="button"
            className="icon-button tiny"
            aria-label="Dismiss"
            onClick={() => dismiss(t.id)}
          >
            <X aria-hidden />
          </button>
        </div>
      ))}
    </div>
  );
}
