/** The page a paired phone opens. It has no Tauri IPC: only the socket from Kumo. */
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../lib/i18n";
import "../lib/i18nUi";
import "../styles/index.css";
import { RemoteApp } from "./RemoteApp";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <RemoteApp />
  </StrictMode>,
);
