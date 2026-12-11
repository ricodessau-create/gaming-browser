import type { Command, Response } from "./contract";

/**
 * Schickt einen Befehl an den Rust-Host.
 *
 * Im Entwicklungsmodus leitet der Vite-Server `/ipc` an den echten
 * `browser-host`-Prozess weiter (siehe vite.config.ts). Ein Tauri-Transport
 * kann hier später ergänzt werden, ohne dass sich die UI ändert.
 */
export async function sendCommand(command: Command): Promise<Response> {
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
