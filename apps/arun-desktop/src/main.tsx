import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import {
  isCandidateWindow,
  isVoiceWindow,
  setCandidateWindowSurface,
  setVoiceWindowSurface,
} from "./lib/appearance";
import "./styles/index.css";

if (isCandidateWindow()) {
  setCandidateWindowSurface(true);
} else if (isVoiceWindow()) {
  setVoiceWindowSurface(true);
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
