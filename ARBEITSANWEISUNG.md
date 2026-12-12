# Arbeitsanweisung für die nächste KI / den nächsten Entwickler

Projekt: **Andromeda Browser** (Repo `ricodessau-create/gaming-browser`, Arbeitsbranch `claude/andromeda-core`, NIE direkt auf `main`).
Nutzer: Rico (Deutsch, kurz und knapp antworten). **Oberste Priorität: Sicherheit und Datenschutz** vor neuen Features.
Nutzer-Präferenz bei Code: vollständige, kopierfertige Dateien mit Pfad vor jedem Codeblock, keine Diffs.

## Struktur
- Projektordner: `gaming-browser/` (Cargo-Workspace + Vite/React/TS). Alle Crates `#![forbid(unsafe_code)]`.
- Rust: `crates/{browser-core,network-engine,resource-manager,game-engine,session-manager,licensing,ipc-contract}`, `native/browser-host` (Host: `handle(Command)->Response`), `native/desktop` (Tauri 2).
- UI: `apps/desktop/src` (`App.tsx`, `bridge/{contract,transport}.ts`, `hooks/{useHost,usePageViewport}.ts`).
- IPC-Vertrag: Rust `ipc-contract` ↔ TS `bridge/contract.ts` (serde `tag=type`, `content=payload`, camelCase) – beide Seiten immer gemeinsam ändern.

## Architektur Tauri (`native/desktop/src/lib.rs`)
- Fenster `main`, Webview `ui` (React) + pro Web-Tab Webview `tab-<uuid>` (`window.add_child`).
- `Host` hinter `Mutex` = einzige Wahrheit. `apply()` führt Befehl aus → `sync_pages()` → Event `host-state` an `ui`.
- Webview-Callbacks (`on_navigation`, `on_page_load`, Titel, `on_new_window`) in eigenen Threads (Deadlock-Gefahr).
- Sicherheit: ACL in `build.rs` + `capabilities/ui.json` (nur Webview `ui` darf `host_command`, `set_page_bounds`); strikte CSP in `tauri.conf.json`. Test bestätigt: Webseite bekommt `not allowed`.

## Prüfen (alles muss grün sein vor jedem Commit)
```
cd gaming-browser
cargo fmt --all && cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npx tsc --noEmit && npm run lint && npm run build
```
Stand zuletzt: alles grün. GUI-Test unter Linux: Xvfb :99 + dbus-run-session + `target/debug/andromeda`, Env nur im Test:
`WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1`. Externe Hosts sind in der Sandbox gesperrt → lokalen Server `python3 -m http.server 8099 --bind 127.0.0.1` nutzen.

## Verifiziert (Tauri, Linux)
UI + IPC, native Tab-Webview positioniert, ACL blockt Seiten-IPC, Tracking-Parameter vor Request entfernt, Zurück, `_blank`-Popup → neuer Tab, Shields-Panel schrumpft Webview um 316 px, Tracker-Unterressourcen werden blockiert und Seiten-Schalter wirkt, Geolocation verweigert; **Berechtigungsanfragen (Linux) werden aktiv abgelehnt** (`deny_permission_requests` in `native/desktop/src/lib.rs`, Handler im Test feuert nachweislich; Dep `webkit2gtk =3.1.0` nur unter Linux).
## Noch NICHT verifiziert
Fensterknöpfe/Ziehen, Tab-Wechsel/Schließen (Hide/Show), Session-Wiederherstellung im App-Datenordner, Resize, `set_page_bounds`-Validierung, HTTP→HTTPS-Abbruchpfad, echte Kamera/Mikro-Hardware (Sandbox hat keine).

## Shields nativ (Schritt 2, Linux erledigt)
- `network-engine::ContentBlocker::webkit_rules(host)` erzeugt WebKit-Content-Blocker-JSON (eine Regel je Host; **keine Alternation `|` im Regex** – WebKit lehnt sie ab; Top-Level-Dokumente nie blockiert; Strikt = Drittanbieter script/document). `None` bei Aus/Seite deaktiviert. Tests in `network-engine`.
- `Host::webkit_rules` reicht das durch. `native/webkit-filter` (nur Linux, `unsafe` über `webkit2gtk-sys`) speichert Regeln im `UserContentFilterStore` (App-Datenordner `shield-filters`) und fügt sie dem `UserContentManager` hinzu; cached je Kennung (FNV-Hash der Regeln).
- `native/desktop/src/lib.rs`: Unter Linux startet jede Tab-Webview mit `about:blank`, lädt die Zielseite erst nach installiertem Filter (sonst Race bei ersten Anfragen). `sync_pages` vergleicht je Tab die Filterkennung und installiert + lädt bei Änderung neu. Fehler beim Filter → Warnung auf stderr, Seite bleibt ungefiltert (fail-open).
- Live-Test: `/etc/hosts` `127.0.0.1 hotjar.com safe.test`, Server auf Port 80 + Testseite mit `<img>`/`<script>` von hotjar.com. Ergebnis: nur `safe.test` kam an; nach Aus-Schalter für die Seite kamen alle drei Anfragen. (Hosts-Eintrag danach entfernen!)
- Bekannte Grenzen: Zähler bleibt 0; Windows/macOS ohne Filter; Strikt nutzt WebKits Drittanbieter-Definition.

## Datenschutz Schritt 3 (teilweise erledigt)
- `session-manager::save` schreibt `session.json` nur für den Besitzer (Unix `0600`, Test `session_file_is_owner_only`).
- **Privatmodus**: `Command::SetPrivateMode{enabled}` (Rust `ipc-contract` + `bridge/contract.ts`), `StateDto.privateMode`; `Host.private_mode` (nur im Speicher). Aktiv → `persist()` schreibt nichts (Test `private_mode_writes_nothing_to_disk`). UI: Schalter im `SettingsPanel`.
- **Grenzen / offen:** Webview-Cookies/Cache/Verlauf der Engine (WebKit-Datenordner) sind NICHT privat – echter Privatmodus braucht eine nicht-persistente Datenablage (WebKit: `WebsiteDataManager::new_ephemeral`, Tauri: `WebviewBuilder::incognito(true)` für neu erstellte Tab-Webviews prüfen). Die Sitzungsdatei ist noch **unverschlüsselt** (nur Dateirechte). Kein „Browserdaten löschen“-Befehl.

## Nächste Schritte (Reihenfolge)
1. ~~Berechtigungsanfragen ablehnen~~ **Linux erledigt.** Offen: Windows (WebView2 `PermissionRequested`) und macOS (WKUIDelegate) – TODO im Code.
2. ~~Shields für Unterressourcen~~ **Linux erledigt.** Offen: macOS (`WKContentRuleListStore`), Windows (WebView2 `WebResourceRequested`), Treffer-Zähler (z. B. per Content-Rule `notify` oder Skript-Hook).
3. **Teilweise erledigt** (siehe oben). Offen: Privatmodus für Webview-Daten (`incognito`), „Browserdaten löschen“, Verschlüsselung von `session.json` (Schlüssel im OS-Schlüsselbund, z. B. Crate `keyring`).
4. Fingerprinting-Schutz, Cookie-Banner-Blocker, EasyList laden.
5. Lesezeichen/Verlauf/Downloads, Game-Mode-Durchsetzung, Tab-Sleeping real, Lizenz, Installer/Updater.

## Git-Regeln
Nie `main` ändern; Branch `claude/andromeda-core`. Commit-Nachricht endet mit:
`Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>` und `Claude-Session: https://claude.ai/code/session_01UDLWGx2MVfV2hq17PLSxWA`.
Nach jedem Schritt diese Datei aktualisieren (Stand, verifiziert, nächste Schritte).

## Änderungslog
- Schritt 1: Linux-Berechtigungssperre implementiert und im Live-Test bestätigt (Debug-Ausgabe danach entfernt).
- Schritt 2: native Shields (Linux) implementiert, regex-Fehler (Alternation) gefunden und behoben, live verifiziert, Regeln in `network-engine` getestet.
- Schritt 3a: Dateirechte 0600 für Sitzungsdatei, Privatmodus (Host + UI) mit Tests.
