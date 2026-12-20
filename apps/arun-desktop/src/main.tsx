import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import {
  isCandidateWindow,
  isOskWindow,
  isTopBarWindow,
  isVoiceWindow,
  setCandidateWindowSurface,
  setOskWindowSurface,
  setTopBarWindowSurface,
  setVoiceWindowSurface,
} from "./lib/appearance";
import "./styles/index.css";

if (isCandidateWindow()) {
  setCandidateWindowSurface(true);
} else if (isVoiceWindow()) {
  setVoiceWindowSurface(true);
} else if (isTopBarWindow()) {
  setTopBarWindowSurface(true);
} else if (isOskWindow()) {
  setOskWindowSurface(true);
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
