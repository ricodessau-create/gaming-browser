# Andromeda Browser

**Surfe. Spiele. Gewinne.** – ein Gaming-Browser mit Rust-Kern und React-Oberfläche.

Code liegt in [`gaming-browser/`](gaming-browser/).

## Starten

```bash
cd gaming-browser
npm install
npm run dev        # baut den Rust-Host und startet UI auf http://127.0.0.1:5173
cargo test --workspace
npm run typecheck && npm run lint && npm run build
```

Im Dev-Modus leitet Vite `POST /ipc` an den echten `browser-host`-Prozess weiter.
Die Sitzung wird in `gaming-browser/.andromeda/session.json` gesichert.

## Aufbau

| Crate | Aufgabe | Vorbild |
| --- | --- | --- |
| `browser-core` | Tabs, Verlauf (zurück/vor), Anheften, Stummschalten | alle |
| `network-engine` | Adressleiste → URL/Suche, Tracking-Parameter entfernen, HTTPS-Upgrade, **Shields** (Filterlisten, Strikt-Modus, Aus pro Seite) | Brave, Firefox |
| `resource-manager` | **Tab-Sleeping** nach Leerlauf, RAM-Budget | Chrome Memory Saver, Opera GX RAM-Limiter |
| `game-engine` | **Game Mode** mit RAM/CPU/Netz-Limits, Auto-Aktivierung auf Spieleseiten | Opera GX GX Control |
| `session-manager` | Sitzung atomar sichern und wiederherstellen | Firefox, Chrome |
| `licensing` | Editionen und Feature-Freigaben (keine Schlüsselprüfung) | – |
| `ipc-contract` | JSON-Vertrag UI ↔ Host (Spiegel: `apps/desktop/src/bridge/contract.ts`) | – |
| `native/browser-host` | Verbindet alle Crates, JSON-Zeilen über stdin/stdout | – |

## Stand

**Fertig und getestet:** Tab-/Verlaufslogik, Adressleisten-Auflösung, Tracking-Schutz,
HTTPS-Upgrade, Filterlisten-Blocker, Tab-Sleeping-Planung, Game Mode, Sitzungs-Wiederherstellung,
IPC-Vertrag, UI mit Shields-, Game-Mode- und Einstellungs-Panel.

**Noch nicht vorhanden – ehrlich gesagt der größte Teil des Weges:**

1. **Echte Render-Engine.** Webseiten erscheinen aktuell nur in einem `iframe`-Vorschaurahmen
   (viele Seiten verbieten das). Nächster Schritt: native Webview (z. B. Tauri/WebView2 oder CEF).
   Erst dort greifen Shields auf echte Netzwerkanfragen, Tab-Sleeping auf echte Prozesse
   und der Stummschalter auf echten Ton.
2. **Erweiterungen** (Chrome Web Store / Firefox-Add-ons), **Sync**, **Passwortmanager**,
   **Lesezeichen, Verlauf, Downloads** (in der UI als „Folgt" deaktiviert).
3. **Opera-GX-Extras:** CPU-/Netzwerk-Limiter erzwingen (Policy existiert, Durchsetzung braucht
   die Engine), FPS-Overlay, Hot-Tabs-Killer, Twitch-/Discord-Seitenleiste.
4. **Brave-Extras:** Fingerprinting-Schutz, Cookie-Banner-Blocker, Standard-Filterlisten
   (EasyList etc.) laden – die Crate kann Listen parsen, liefert aber nur eine kleine eingebaute mit.
5. Echte **Lizenzprüfung** und Installer/Updater.
