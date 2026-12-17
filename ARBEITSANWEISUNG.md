# Arbeitsanweisung für die nächste KI / den nächsten Entwickler

Projekt: **Andromeda Browser** (Repo `ricodessau-create/gaming-browser`, Arbeitsbranch `claude/andromeda-core`, NIE direkt auf `main`).
Nutzer: Rico (Deutsch, kurz und knapp antworten). **Oberste Priorität: Sicherheit und Datenschutz** vor neuen Features.
Nutzer-Präferenz bei Code: vollständige, kopierfertige Dateien mit Pfad vor jedem Codeblock, keine Diffs.

## ⚠️ Noch zu erledigen (Stand: aktuell, nach Schritt 6)

Reihenfolge = Priorität (Sicherheit/Datenschutz zuerst, dann Funktionen).

**Sicherheit & Datenschutz**
- [x] `session.json` und `library.json` verschlüsselt (Schritt 8, Crate `secure-store`, ChaCha20-Poly1305).
- [x] Schlüssel liegt im OS-Schlüsselbund (Schritt 9, Crate `keyring` 4, `secure_store::default_key`); ohne Schlüsselbund Rückfall auf `store.key` (0600). **Nicht live mit echtem Schlüsselbund getestet** (Sandbox hat keinen) – auf Windows/macOS/Desktop-Linux prüfen: nach dem ersten Start darf `store.key` nicht mehr existieren.
- [ ] Berechtigungssperre (Kamera/Mikro/Ort/Benachrichtigungen) auf **Windows** (WebView2 `PermissionRequested`) und **macOS** (WKUIDelegate) – TODO steht im Code (`deny_permission_requests`).
- [ ] Tracker-Blockierung auf **Windows** (WebView2 `WebResourceRequested`) und **macOS** (`WKContentRuleListStore`) – nur Linux ist fertig.
- [ ] Shields-Zähler „blockiert“ (bleibt 0, WebKit meldet keine Treffer): z. B. Content-Rule `notify`/Skript-Hook.
- [ ] Fingerprinting-Schutz, Cookie-Banner-Blocker, große Filterlisten (EasyList/EasyPrivacy) laden und aktuell halten.
- [x] Filter-Fehler: Standard bleibt fail-open (Warnung), **Strikt ist fail-closed** (Schritt 10): `webkit_filter::apply` ruft `done(bool)`, `install_shields(..., fail_closed)` navigiert bei Fehler auf `about:blank`. **Pfad nicht live getestet** (Fehler schwer zu erzwingen, z. B. `shield-filters` als Datei statt Ordner anlegen + Strikt einstellen) – beim Testen auch eine Fehlermeldung/Leerseite in der UI erwägen.

**Funktionen**
- [ ] Downloads: Fortschrittsanzeige und Abbrechen offen (wry/Tauri 2 bietet im `on_download`-Handler weder Fortschritt noch Abbruch – nur Linux per WebKit-`WebKitDownload` über FFI oder `received-data`-Signal möglich; Nachfrage bei gefährlichen Typen noch offen). „Im Ordner zeigen“ ist fertig (Schritt 11).
- [x] Verlauf: Suche + Datumsgruppen fertig (Schritt 12). Lesezeichen-Ordner (einstufig) + HTML-Export fertig (Schritt 13). HTML-Import fertig (Schritt 14). [ ] Echte verschachtelte Ordner offen (Import flacht auf den innersten Namen ab).
- [ ] Ressourcenmonitor-Panel (deaktiviert), Game-Mode-Durchsetzung (CPU/Netz-Limits, FPS-Overlay). [x] Tab-Sleeping und Stummschalten fertig, nur Linux (Schritt 16); Windows/macOS: WebView2 `IsMuted` / WKWebView-Äquivalent und Audio-Erkennung fehlen (dort schläft nie ein Tab, Stumm wirkungslos).
- [ ] Erweiterungen, Sync, Passwortmanager, Lizenzprüfung (aktuell kein Key-Check).
- [ ] Installer/Auto-Update und vollständige Windows/macOS-Funktionsunterstützung.
- [x] GitHub-Actions-CI angelegt: Rust-Workspace-Check auf Linux/Windows/macOS, Linux-Tests + Clippy sowie Frontend-Typecheck/Lint/Build. PR #14 am 17.12. in `main` gemergt; Workflow ist aktiv, aber GitHub meldet bislang keine zugehörigen Läufe.

**Noch nicht live verifiziert (Tauri):** Fensterknöpfe (Xvfb hat keinen Window-Manager → Minimieren/Maximieren/Ziehen auf echtem Desktop prüfen), Resize, `set_page_bounds`-Validierung, HTTP→HTTPS-Abbruchpfad, echte Kamera/Mikro-Hardware, Windows/macOS. **Live verifiziert (Schritt 15, Xvfb):** Lesezeichen setzen, Ordner anlegen/gruppieren, HTML-Export (Datei korrekt, `xdg-open` auf den Ordner aufgerufen), HTML-Import über GTK-Datei-Dialog (1 importiert, `javascript:` übersprungen, Ordner übernommen), neuer Tab/Tab-Wechsel/Tab schließen, Sitzungswiederherstellung nach Neustart (2 Tabs, Lesezeichen, verschlüsselte Dateien).

**Git:** PR #2 wurde am 16.12. auf ausdrückliche Anweisung von Rico nach `main` gemergt (`ef5c2e0`). **Standing-Anweisung von Rico (16.12.): Änderungen immer sofort nach `main` mergen** – nach jedem Schritt: auf `claude/andromeda-core` committen/pushen, PR gegen `main` anlegen (`gh api repos/ricodessau-create/gaming-browser/pulls`) und direkt mergen (`PUT .../pulls/<nr>/merge`, merge_method=merge). Danach `git pull origin main` bzw. Branch auf `main` aktualisieren. PR #1 (`feature/andromeda-gaming-browser-foundation`) stammt nicht aus dieser Arbeit, hat fehlschlagende Checks und überschneidet sich vermutlich – vor einem Merge klären.

Nach jedem Schritt: erledigte Punkte hier abhaken, neue ergänzen, Änderungslog unten fortschreiben.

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

## Datenschutz Schritt 3 (erledigt bis auf Verschlüsselung)
- `session-manager::save` schreibt `session.json` nur für den Besitzer (Unix `0600`).
- **Privatmodus**: `Command::SetPrivateMode`, `StateDto.privateMode`, Host schreibt dann nichts (`persist()` früh zurück). Desktop: `sync_pages` baut bei Wechsel alle Seiten-Webviews neu (`WebviewBuilder::incognito(private)`), Cookies/Cache sind getrennt (live verifiziert: privat = leerer Cookie-Speicher, nach Ausschalten wieder der normale). Offene Tabs laden dabei neu.
- **Neuladen** (`Command::Reload`): vorher wirkungslos in Tauri (nur iframe-Neuaufbau)! Jetzt ruft `apply_with` `webview.reload()`. Live verifiziert (Server sieht Anfrage).
- **Browserdaten löschen** (`Command::ClearBrowsingData`): Host setzt Tabs zurück + löscht `session.json`; Desktop ruft `clear_all_browsing_data()` (Cookies/Cache). UI: Zwei-Klick-Schaltfläche in den Einstellungen. Live verifiziert (Cookie danach weg, Tab „Neuer Tab").
- **WICHTIG zum Testen:** Tauri bettet `dist/` zur Compile-Zeit ein → nach UI-Änderungen erst `npm run build`, dann `cargo build -p andromeda-desktop` (sonst läuft die alte UI).
- UI-Fix: Auswahlfeld in Einstellungen war unleserbar (weiß auf hell) → dunkles Styling.
- Verschlüsselung erledigt (Schritt 8): Format `ANDV1`+Nonce+Chiffretext; alte Klartextdateien werden gelesen und beim nächsten Speichern verschlüsselt. Schlüssel: OS-Schlüsselbund mit Dateirückfall (Schritt 9). Privatmodus-Tabs werden beim Neustart nicht wiederhergestellt (gewollt).

## Verlauf und Lesezeichen (Schritt 4, erledigt)
- Neue Crate `crates/library` (`Library`: `record_visit`, `toggle_bookmark`, `remove_*`, `clear_history`, `save`/`load`). Nur http(s), Zugangsdaten und Fragment werden aus der URL entfernt, Limits 5000 Verlauf / 2000 Lesezeichen, Datei `library.json` neben `session.json` mit `0600`, geladene Einträge werden erneut geprüft. 8 Tests.
- Host: Verlauf wird bei `FinishLoading{success:true}` aufgezeichnet, **nie im Privatmodus**; Lesezeichen/Verlauf werden im Privatmodus nicht auf die Platte geschrieben. `ClearBrowsingData` löscht den Verlauf (auch auf der Platte), **Lesezeichen bleiben**. Neue Befehle: `toggleBookmark`, `removeBookmark`, `removeHistoryEntry`, `clearHistory`, `getLibrary` (Antwort `Response::Library`). `StateDto.activeBookmarked` und `libraryRevision` (UI lädt die Liste bei Änderung neu).
- UI: Stern in der Adressleiste, Seitenleisten-Einträge „Verlauf“/„Lesezeichen“ öffnen `LibraryPanel` (Klick öffnet im aktiven Tab, X entfernt, „Leeren“). Live verifiziert inkl. Datei und Rechte `600`.
- Offen: Verlauf-Suche/Gruppierung nach Datum, Lesezeichen-Ordner, Import/Export (z. B. HTML wie Firefox/Chrome), Downloads-Panel, Ressourcenmonitor-Panel (weiterhin deaktiviert).

## Downloads (Schritt 5, erledigt)
- Neue Crate `crates/downloads`: `is_allowed_source` (nur http/https), `sanitize_file_name` (Pfadteile, Steuerzeichen, RTL-Override, Windows-Gerätenamen, Länge), `is_dangerous` (Doppelendungen wie `foto.jpg.exe`), `unique_path` (nie überschreiben). 4 Tests.
- Host: `begin_download`/`finish_download` (bewusst **nicht** als IPC-Befehl, damit die UI nichts vortäuschen kann), `StateDto.downloads` (nur im Speicher, max. 100, bei „Alles löschen“ geleert), Befehle `removeDownload`, `clearDownloads`. UI: `DownloadsPanel`, Warnhinweis bei gefährlichen Typen.
- Desktop: `handle_download` + `download_directory` (System-Downloadordner, sonst `<AppData>/downloads`).
- **WICHTIG (Sicherheitslücke gefunden und geschlossen):** wry registriert standardmäßig einen Download-Handler, der **jeden** Download erlaubt (`download_started_handler: Some(|_,_| true)`). Unter Linux entscheidet der **zuerst registrierte** Handler des gemeinsamen `WebContext` für alle Webviews – das ist die **UI-Webview**. Darum muss `.on_download(...)` auch am UI-WebviewBuilder hängen (siehe `run()`), sonst greifen die Regeln nicht und Dateien landen z. B. im Arbeitsverzeichnis. Nach Änderungen an Webview-Erzeugung immer mit einem Server testen, der `Content-Disposition: attachment; filename="../../evil.exe"` sendet (Datei muss bereinigt im Download-Ordner landen, nie im cwd).
- Offen: Windows/macOS ungetestet; Dateien werden mit Standardrechten gespeichert; keine Fortschrittsanzeige; kein Abbrechen.

## Adressleisten-Vorschläge (Schritt 6, erledigt)
- `Library::suggest(query, limit)` (crate `library`): Treffer in Titel/Adresse, Lesezeichen vor Verlauf, Adress-Präfix vor sonstigen Treffern, dedupliziert, nur lokal. Test `suggestions_rank_bookmarks_and_prefixes_first_and_dedupe`.
- IPC: `Command::Suggest{query}` → `Response::Suggestions{items}` (max. 6). **Im Privatmodus nur Lesezeichen, kein Verlauf** (Host-Test).
- UI (`App.tsx`): Liste unter der Adressleiste ab erster Eingabe (120 ms Entprellung), Pfeiltasten + Enter, Esc schließt, Klick per `onMouseDown`. Wichtig: die native Webview liegt über der UI, daher schiebt `marginTop` am `.page-viewport` die Seite nach unten, solange Vorschläge offen sind (sonst würde die Liste verdeckt). Der Hook für die Abfrage muss VOR dem frühen `return` in `App` stehen (ESLint `rules-of-hooks`).
- Live verifiziert (Tippen „zwe" zeigt „★ Zwei").
- Offen: Vorschläge für Suchbegriffe der Suchmaschine, Entfernen einzelner Vorschläge, Vorschlag-Hervorhebung des Treffers.

## Nächste Schritte
Siehe Abschnitt „Noch zu erledigen“ ganz oben (dort gepflegt).

## Git-Regeln
Nie `main` ändern; Branch `claude/andromeda-core`. Commit-Nachricht endet mit:
`Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>` und `Claude-Session: https://claude.ai/code/session_01UDLWGx2MVfV2hq17PLSxWA`.
Nach jedem Schritt diese Datei aktualisieren (Stand, verifiziert, nächste Schritte).

## Änderungslog
- 17.12. (Schritt 17): `.github/workflows/ci.yml` ergänzt. CI prüft Rust auf Linux/Windows/macOS sowie Rust-Tests/Clippy und React/TypeScript-Build. PR #14 in `main` gemergt. Der Workflow ist aktiv; GitHub liefert für den Merge-Commit noch keine Workflow-Läufe zurück. CI daher noch nicht als grün verifiziert.
- Schritt 1: Linux-Berechtigungssperre implementiert und im Live-Test bestätigt (Debug-Ausgabe danach entfernt).
- Schritt 2: native Shields (Linux) implementiert, regex-Fehler (Alternation) gefunden und behoben, live verifiziert, Regeln in `network-engine` getestet.
- Schritt 3a: Dateirechte 0600 für Sitzungsdatei, Privatmodus (Host + UI) mit Tests.
- Schritt 3b: Privatmodus jetzt auch für Webview-Daten (incognito), Neuladen repariert, „Browserdaten löschen“, Select-Styling, Tests.
- Schritt 4: Verlauf + Lesezeichen (Crate `library`, Host-Befehle, UI), live getestet.
- Schritt 5: Downloads (Crate `downloads`, Host, Panel, Warnung); Lücke „wry erlaubt jeden Download“ geschlossen.
- Schritt 6: Adressleisten-Vorschläge (Crate `library`, Host, UI), live getestet. PR #2 nach `main` gemergt.

- 16.12. (Schritt 7): UI zeigt den Shields-Zähler nur noch, wenn er > 0 ist (nativ liefert WebKit keine Trefferdaten → vorher irreführend "0 blockiert"); sonst "Schutz aktiv". Zähler-Punkt in der Todo-Liste bleibt offen (echte Zählung bräuchte eigenen Request-Hook, z. B. WebKit-Content-Blocker-Notifications gibt es nicht).

- 16.12. (Schritt 8): Neue Crate `crates/secure-store` (`seal`/`open`, `KeyProvider`, `FileKeyProvider` → `<AppData>/store.key`). `session_manager::{save,load}_with_key`, `Library::{save,load}_with_key`, `Host::with_key`. Desktop-App: kann der Schlüssel nicht erzeugt werden, wird NICHTS gespeichert (kein Klartext-Fallback). Live geprüft: `session.json` beginnt mit `ANDV1`, keine URL im Klartext. Tests: 5 in secure-store + 1 im Host.

- 17.12. (Schritt 9): `KeyringProvider<B: SecretBackend>` + `KeyringBackend` (keyring-Crate), Migration einer vorhandenen `store.key` in den Schlüsselbund (Datei wird erst nach Rücklesen gelöscht), `default_key(dir)` in der Desktop-App. 3 neue Tests mit Fake-Backend. Achtung: Fällt der Schlüsselbund später aus, nachdem er den Schlüssel hielt, entsteht ein neuer Dateischlüssel und alte Daten sind unlesbar (Host startet dann leer).

- 17.12. (Schritt 10): fail-closed für Shields „Strikt“ (`Host::shields_fail_closed`, `done(bool)` im webkit-filter). clippy/Tests grün, App startet ohne Panik. Windows/macOS-Berechtigungen und -Blocker bewusst NICHT begonnen: ungetesteter Sicherheitscode ohne Testumgebung; auf einer Windows-/macOS-Maschine umsetzen.

- 17.12. (Schritt 11): `Command::RevealDownload{id}` (Rust+TS), `Host::finished_download_name`, `reveal_in_file_manager` in der Desktop-App (Linux `xdg-open <Ordner>`, Windows `explorer /select,`, macOS `open -R`; öffnet nie die Datei; Name wird erneut bereinigt, Datei muss im Download-Ordner liegen). Button nur bei fertigen Downloads. Tests: Host + downloads grün. **Nicht live geprüft** (kein Dateimanager in der Sandbox).

- 17.12. (Schritt 12): `apps/desktop/src/lib/groupHistory.ts` (`groupByDay`, `matchesQuery`, lokale Mitternacht, Zeiten in Unix-Sekunden), Suchfeld in `LibraryPanel` (Verlauf und Lesezeichen; mehrere Suchwörter = UND). Logik per Node-Skript in zwei Zeitzonen geprüft (kein JS-Test-Runner im Projekt – ggf. Vitest einführen). UI nicht live per Screenshot geprüft.

- 17.12. (Schritt 13): `Bookmark.folder` (`#[serde(default)]`, alte Dateien laden weiter), `clean_folder`, `Library::set_bookmark_folder`, `Library::export_html` (Netscape-Format, alle Texte HTML-maskiert), `Command::SetBookmarkFolder`/`ExportBookmarks` (Rust+TS), `BookmarkDto.folder`; Desktop schreibt `bookmarks.html` mit `unique_path` in den Download-Ordner und zeigt ihn im Dateimanager. UI: Ordner-Eingabe inline (kein `window.prompt`, in Tauri unsicher), Gruppierung nach Ordner, Export-Button mit Statusmeldung. Rust-Tests (Escaping, alte Dateien) grün; **UI nicht live geprüft**.

- 17.12. (Schritt 14): `Library::import_html` (eigener tolerant-linearer Tag-Scanner ohne DOM: nur `<A HREF>`, `<H3>`, `<DL>`; Entities dekodiert, Markup im Titel entfernt, nur http(s) via `clean_url`, Duplikate/Limit 2000/5 MB übersprungen bzw. abgelehnt), `Command::ImportBookmarks{html}` → `Response::Imported{added,skipped}` (Rust+TS). UI: Datei-Auswahl (`<input type=file>`, liest per `File.text()`), Statusmeldung. Tests: Import (Sicherheit, Entities, Ordner, Duplikate), Roundtrip mit Export, Limits, kaputtes HTML, Host-IPC – alle grün. **Nicht live geprüft:** ob der Datei-Dialog im Tauri-WebView (WebKitGTK/WebView2) öffnet; falls nicht, Tauri-Dialog-Plugin nutzen und Pfad im Host lesen.

- 17.12. (Schritt 15): Live-Durchklick der Oberfläche in Xvfb (Screenshots per `import -window root`, Eingaben per `xdotool`; im GTK-Dateidialog `xdotool type` mit `--delay 120` und kurzem Pfad, sonst verschluckt die Autovervollständigung Zeichen). Alles Genannte funktionierte. Kleine CSS-Korrektur (`.panel-button` ohne Umbruch).

- 17.12. (Schritt 16): `set_page_muted` (WebKitGTK `set_is_muted`, in `sync_pages` bei Änderung von `tab.is_muted`) und Tab-Sleeping: `Pages.{muted,last_active,sleeping}`, Hintergrund-Thread `sleep_idle_tabs` (alle 5–30 s … Ablauf `SLEEP_AFTER` = 10 min, nicht der aktive Tab, nie bei laufendem Ton – `page_plays_audio`, im Zweifel `true`). Schlafender Tab: Webview geschlossen, URL bleibt, beim Aktivieren neu geladen (Formulareingaben gehen verloren). Debug-Builds: `ANDROMEDA_SLEEP_SECS=15` zum Testen. **Live verifiziert:** Tab schlief ein (WebKit-Prozesse 3→2), Reload beim Zurückwechseln (Server-Log mit `Cache-Control: no-store`-Server), Stumm: WebKit meldet `is_muted` true/false. Offen: UI-Anzeige für schlafende Tabs (abgedunkelt), Einstellung/Ausnahmen (z. B. Game-Mode-Tabs nie schlafen lassen), Ton-Symbol bei laufendem Audio.
