import { useCallback, useEffect, useState } from "react";
import { Eye, EyeOff, KeyRound, LogIn, Trash2 } from "lucide-react";
import type { Command, PasswordItem, StateDto } from "../bridge/contract";
import { sendCommand } from "../bridge/transport";

/** Passwörter: Liste ohne Klartext; ausgefüllt wird nur auf Knopfdruck und nur auf der passenden Seite. */
export function PasswordsPanel({ state }: { state: StateDto }) {
  const [items, setItems] = useState<PasswordItem[]>([]);
  const [available, setAvailable] = useState(true);
  const [message, setMessage] = useState<string | null>(null);
  const [shown, setShown] = useState<{ id: string; password: string } | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const [site, setSite] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");

  const run = useCallback(async (command: Command) => {
    try {
      const response = await sendCommand(command);
      if (response.type === "error") setMessage(response.payload.message);
      else setMessage(null);
      if (response.type === "passwords") {
        setItems(response.payload.items);
        setAvailable(response.payload.available);
      }
      return response;
    } catch {
      setMessage("Passwörter konnten nicht geladen werden.");
      return null;
    }
  }, []);

  // Beim Seitenwechsel neu laden, damit „passt zur Seite“ stimmt.
  const activeUrl = state.tabs.find((tab) => tab.id === state.activeTabId)?.url;
  useEffect(() => {
    void run({ type: "getPasswords" });
  }, [run, activeUrl]);

  return (
    <div className="panel">
      <div className="panel-heading">
        <KeyRound size={16} />
        <strong>Passwörter</strong>
      </div>
      {!available && <small>Nicht verfügbar: Schlüssel oder Passwortdatei nicht lesbar.</small>}
      {message && <small role="alert">{message}</small>}
      {available && items.length === 0 && <small>Noch nichts gespeichert.</small>}
      <ul className="library-list">
        {items.map((item) => (
          <li key={item.id}>
            <div className="library-link">
              <span className="library-title">{item.username || "(ohne Benutzername)"}</span>
              <span className="library-url">{item.origin}</span>
              {shown?.id === item.id && <code className="password-shown">{shown.password}</code>}
            </div>
            {item.matches && (
              <button
                className="library-remove"
                aria-label="Ausfüllen"
                title="Auf dieser Seite ausfüllen"
                onClick={() => void run({ type: "fillPassword", payload: { id: item.id } })}
              >
                <LogIn size={14} />
              </button>
            )}
            <button
              className="library-remove"
              aria-label={shown?.id === item.id ? "Verbergen" : "Anzeigen"}
              title={shown?.id === item.id ? "Verbergen" : "Anzeigen"}
              onClick={async () => {
                if (shown?.id === item.id) return setShown(null);
                const response = await run({ type: "revealPassword", payload: { id: item.id } });
                if (response?.type === "password") setShown({ id: item.id, password: response.payload.password });
              }}
            >
              {shown?.id === item.id ? <EyeOff size={14} /> : <Eye size={14} />}
            </button>
            <button
              className={`library-remove ${deleting === item.id ? "danger" : ""}`}
              aria-label="Löschen"
              title={deleting === item.id ? "Noch einmal klicken zum Löschen" : "Löschen"}
              onClick={() => {
                if (deleting !== item.id) return setDeleting(item.id);
                setDeleting(null);
                void run({ type: "removePassword", payload: { id: item.id } });
              }}
              onBlur={() => setDeleting(null)}
            >
              <Trash2 size={14} />
            </button>
          </li>
        ))}
      </ul>
      {available && !state.privateMode && (
        <form
          className="password-form"
          onSubmit={async (event) => {
            event.preventDefault();
            const response = await run({ type: "savePassword", payload: { site, username, password } });
            if (response?.type === "passwords") {
              setSite("");
              setUsername("");
              setPassword("");
            }
          }}
        >
          <input aria-label="Seite" placeholder="Seite, z. B. example.com" value={site} onChange={(event) => setSite(event.target.value)} required />
          <input aria-label="Benutzername" placeholder="Benutzername oder E-Mail" value={username} autoComplete="off" onChange={(event) => setUsername(event.target.value)} />
          <input aria-label="Passwort" placeholder="Passwort" type="password" value={password} autoComplete="new-password" onChange={(event) => setPassword(event.target.value)} required />
          <button
            type="button"
            className="panel-button"
            onClick={async () => {
              const response = await run({ type: "generatePassword" });
              if (response?.type === "password") setPassword(response.payload.password);
            }}
          >
            Starkes erzeugen
          </button>
          <button type="submit" className="panel-button">
            Speichern
          </button>
        </form>
      )}
      <small>
        Verschlüsselt auf diesem Gerät. Es gibt kein Master-Passwort: Wer in deinem Benutzerkonto
        angemeldet ist, kann die Passwörter anzeigen.
      </small>
    </div>
  );
}
