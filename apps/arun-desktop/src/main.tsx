import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { isCandidateWindow, setCandidateWindowSurface } from "./lib/appearance";
import "./styles/index.css";

if (isCandidateWindow()) {
  setCandidateWindowSurface(true);
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
