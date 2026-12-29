// The capture window's page (capture.html): the look of the main window and one small form.
import React from "react";
import ReactDOM from "react-dom/client";
import "./design/index.css";
import { appearance } from "./core/appearance";
import { CaptureWindow } from "./features/capture/CaptureWindow";
import { AppearanceProvider } from "./theme-kit/ui/AppearanceProvider";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <AppearanceProvider appearance={appearance}>
      <CaptureWindow />
    </AppearanceProvider>
  </React.StrictMode>,
);
