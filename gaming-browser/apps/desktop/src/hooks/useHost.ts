import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import type { Command, StateDto } from "../bridge/contract";
import { isTauri, sendCommand } from "../bridge/transport";

export type HostConnection = {
  state: StateDto | null;
  error: string | null;
  send: (command: Command) => Promise<void>;
};

/** Hält den Zustand des Rust-Hosts und sendet Befehle. Der Host ist die einzige Wahrheit. */
export function useHost(): HostConnection {
  const [state, setState] = useState<StateDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  const send = useCallback(async (command: Command) => {
    try {
      const response = await sendCommand(command);

      if (response.type === "state") {
        setState(response.payload);
        setError(null);
      } else if (response.type === "error") {
        setError(response.payload.message);
      }
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    }
  }, []);

  useEffect(() => {
    void send({ type: "getState" });
  }, [send]);

  // Der Kern meldet Änderungen, die nicht von der UI kamen (Link-Klick, neuer Titel, Popup).
  useEffect(() => {
    if (!isTauri) return;

    const unlisten = listen<StateDto>("host-state", (event) => setState(event.payload));

    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);

  return { state, error, send };
}
