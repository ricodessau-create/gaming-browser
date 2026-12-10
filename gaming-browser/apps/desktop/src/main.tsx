import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";
import "./branding.css";
import "./gaming.css";
import "./gaming-branding.css";

const rootElement = document.getElementById("root");

if (!rootElement) {
  throw new Error("Andromeda Browser konnte den Anwendungseinstieg nicht finden.");
}

ReactDOM.createRoot(rootElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
