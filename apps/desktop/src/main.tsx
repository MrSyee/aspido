import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./styles.css";

const root = document.getElementById("root");
const verificationTheme = import.meta.env.VITE_THEME;

if (verificationTheme === "light" || verificationTheme === "dark") {
  document.documentElement.dataset.theme = verificationTheme;
}

if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
