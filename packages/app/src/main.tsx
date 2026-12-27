import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BluefoxApp } from "./App.js";
import "./app.css";
import { exchangeBootstrapFromHash } from "./store/api.js";
import { eventStore } from "./store/event-store.js";

async function boot() {
  await exchangeBootstrapFromHash();
  eventStore.start();
  const rootEl = document.getElementById("root");
  if (!rootEl) return;
  createRoot(rootEl).render(
    <StrictMode>
      <BluefoxApp />
    </StrictMode>,
  );
}

void boot();
