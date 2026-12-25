import "@fontsource-variable/hanken-grotesk/wght.css";
import "@fontsource/ibm-plex-mono/400.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { initTheme } from "./lib/theme";
import "./styles.css";

function render() {
  createRoot(document.getElementById("root") as HTMLElement).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

initTheme();

// The browser demo replaces the Tauri bridge before the first render. In the
// regular build the condition is statically false and the module is dropped.
if (import.meta.env.VITE_DEMO) {
  void import("./demo/backend").then((demo) => {
    demo.install();
    render();
  });
} else {
  render();
}
