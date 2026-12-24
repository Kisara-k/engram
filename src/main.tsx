import React from "react";
import ReactDOM from "react-dom/client";
// The design sheets come first, so a feature's own sheet wins over them.
import "./design/index.css";
import { App } from "./app/App";
import { appearance } from "./core/appearance";
import { AppearanceProvider } from "./theme-kit/ui/AppearanceProvider";

/** Keeps a rendering fault from leaving a blank window. Notes are on disk; reloading is safe. */
class Boundary extends React.Component<{ children: React.ReactNode }, { fault: string | null }> {
  state = { fault: null as string | null };
  static getDerivedStateFromError(error: unknown) {
    return { fault: error instanceof Error ? error.message : String(error) };
  }
  render() {
    if (this.state.fault === null) return this.props.children;
    return (
      <div className="workspace">
        <div className="first-run">
          <div className="first-card glass">
            <h2>Something went wrong</h2>
            <p className="secondary">Your notes are safe on disk. Reloading brings the window back.</p>
            <p className="hint">{this.state.fault}</p>
            <div className="line">
              <button type="button" className="btn primary" onClick={() => window.location.reload()}>
                Reload
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Boundary>
      <AppearanceProvider appearance={appearance}>
        <App />
      </AppearanceProvider>
    </Boundary>
  </React.StrictMode>,
);
