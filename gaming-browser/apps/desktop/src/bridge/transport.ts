import { invoke } from "@tauri-apps/api/core";
import type { Command, Response } from "./contract";

/** Läuft die Oberfläche in der Desktop-App (Tauri) statt im Entwicklungs-Browser? */
export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Schickt einen Befehl an den Rust-Host.
 *
 * In der Desktop-App geht er direkt per IPC an den Kern. Im Entwicklungsmodus
 * leitet der Vite-Server `/ipc` an den echten `browser-host`-Prozess weiter
 * (siehe vite.config.ts).
 */
export async function sendCommand(command: Command): Promise<Response> {
  if (isTauri) {
    return await invoke<Response>("host_command", { command });
  }

  const reply = await fetch("/ipc", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(command)
  });

  if (!reply.ok) {
    throw new Error(`Kern nicht erreichbar (HTTP ${reply.status})`);
  }

  return (await reply.json()) as Response;
}

export type PageBounds = { x: number; y: number; width: number; height: number };

/** Meldet der Desktop-App, wo die native Webseiten-Webview liegen soll. */
export async function setPageBounds(bounds: PageBounds, side = false): Promise<void> {
  if (!isTauri) return;
  await invoke("set_page_bounds", { ...bounds, side });
}
