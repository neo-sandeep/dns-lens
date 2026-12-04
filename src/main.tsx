import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
// Fonts are bundled locally; DNS Lens makes no font or CDN requests.
import "@fontsource-variable/saira/wdth.css";
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "./styles/tokens.css";
import "./styles/app.css";
import { App } from "./app/App";
import { initTheme } from "./lib/theme";

initTheme(); // before the first render, so there is no light flash in dark mode

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
