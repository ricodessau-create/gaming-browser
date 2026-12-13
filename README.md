# Andromeda Browser

> **Offene Aufgaben und Übergabe an die nächste KI/Entwickler: [ARBEITSANWEISUNG.md](ARBEITSANWEISUNG.md)**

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

### Desktop-App (Tauri 2, native Webview)

```bash
# Linux: sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev
cd gaming-browser
npm install && npm run build
cargo run -p andromeda-desktop      # Binary: andromeda
```

Jeder Web-Tab ist eine eigene native Webview (`tab-<uuid>`); die React-UI (`ui`) ist die einzige
mit Zugriff auf IPC-Befehle (Tauri-ACL, siehe `native/desktop/capabilities/ui.json`).
**Nie** `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` im Alltag setzen – nur für Tests in Containern.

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
| `native/desktop` | **Tauri-App**: Fenster, UI-Webview + je Tab eine native Webview, Navigationsrichtlinie | – |

## Stand

**Fertig und getestet:** Tab-/Verlaufslogik, Adressleisten-Auflösung, Tracking-Schutz,
HTTPS-Upgrade, Filterlisten-Blocker, Tab-Sleeping-Planung, Game Mode, Sitzungs-Wiederherstellung,
IPC-Vertrag, UI mit Shields-, Game-Mode- und Einstellungs-Panel.

**Noch nicht vorhanden – ehrlich gesagt der größte Teil des Weges:**

1. **Shields blockieren Unterressourcen jetzt nativ – aber nur unter Linux** (WebKit-Content-Blocker,
   Crate `native/webkit-filter`, einziger `unsafe`-Ort). Stufe, Seiten-Schalter und Strikt-Modus wirken
   (live getestet: Tracker-Anfragen kommen nicht beim Server an). **Offen:** Windows (WebView2) und
   macOS (WKContentRuleList) blockieren noch nichts; der „blockiert“-Zähler bleibt 0 (WebKit meldet
   keine Treffer); Tab-Sleeping und Stummschalter wirken noch nicht auf echte Prozesse/Ton;
   Kamera/Mikro/Ort werden unter Linux abgelehnt, Windows/macOS noch nicht.
2. **Erweiterungen** (Chrome Web Store / Firefox-Add-ons), **Sync**, **Passwortmanager**,
   **Lesezeichen, Verlauf, Downloads** (in der UI als „Folgt" deaktiviert).
3. **Opera-GX-Extras:** CPU-/Netzwerk-Limiter erzwingen (Policy existiert, Durchsetzung braucht
   die Engine), FPS-Overlay, Hot-Tabs-Killer, Twitch-/Discord-Seitenleiste.
4. **Brave-Extras:** Fingerprinting-Schutz, Cookie-Banner-Blocker, Standard-Filterlisten
   (EasyList etc.) laden – die Crate kann Listen parsen, liefert aber nur eine kleine eingebaute mit.
5. Echte **Lizenzprüfung** und Installer/Updater.
