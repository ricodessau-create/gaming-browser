import { useCallback, useEffect, useState } from "react";
import type { Command, StateDto } from "../bridge/contract";
import { sendCommand } from "../bridge/transport";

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
      setError(failure instanceof Error ? failure.message : "Unbekannter Fehler");
    }
  }, []);

  useEffect(() => {
    void send({ type: "getState" });
  }, [send]);

  return { state, error, send };
}
