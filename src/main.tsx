import React from "react";
import ReactDOM from "react-dom/client";
// The design sheets come first, so a feature's own sheet wins over them.
import "./design/tokens.css";
import "./design/base.css";
import "./design/controls.css";
import "./design/shell.css";
import "./design/content.css";
import { App } from "./app/App";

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
        <div className="welcome">
          <div className="welcome-card glass">
            <h2>Something went wrong</h2>
            <p className="muted">Your notes are safe on disk. Reloading brings the window back.</p>
            <p className="hint">{this.state.fault}</p>
            <div className="row">
              <button type="button" className="primary-button" onClick={() => window.location.reload()}>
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
      <App />
    </Boundary>
  </React.StrictMode>,
);
