# Arbeitsanweisung für die nächste KI / den nächsten Entwickler

Projekt: **Andromeda Browser** (Repo `ricodessau-create/gaming-browser`, Arbeitsbranch `claude/andromeda-core`, NIE direkt auf `main`).
Nutzer: Rico (Deutsch, kurz und knapp antworten). **Oberste Priorität: Sicherheit und Datenschutz** vor neuen Features.
Nutzer-Präferenz bei Code: vollständige, kopierfertige Dateien mit Pfad vor jedem Codeblock, keine Diffs.

## ⚠️ Noch zu erledigen (Stand: 18.12.2026, nach Schritt 26)

Reihenfolge = Priorität (Sicherheit/Datenschutz zuerst, dann Funktionen).

**Sicherheit & Datenschutz**
- [ ] Schlüsselbund-Integration auf Windows/macOS/Desktop-Linux live testen: Nach dem ersten Start darf `store.key` nicht mehr existieren; Verhalten bei nicht verfügbarem Schlüsselbund prüfen.
- [x] Berechtigungssperre (Kamera/Mikro/Ort/Benachrichtigungen) plattformübergreifend über Tauri `on_permission_request` (Windows/WebView2, macOS/WKUIDelegate, Linux/WebKitGTK); jede Anfrage wird explizit abgelehnt.
- [ ] Tracker-Blockierung auf **Windows** (WebView2 `WebResourceRequested`) und **macOS** (`WKContentRuleListStore`) – bisher nur Linux fertig.
- [ ] Shields-Zähler „blockiert“ (echte Trefferzählung fehlt; WebKit liefert keine Trefferdaten).
- [ ] Fingerprinting-Schutz, Cookie-Banner-Blocker sowie große Filterlisten (EasyList/EasyPrivacy) laden und aktuell halten.
- [ ] Fail-closed-Pfad für Shields „Strikt“ live testen (Fehler gezielt auslösen, z. B. `shield-filters` als Datei statt Ordner anlegen); UI-Fehlermeldung/Leerseite bewerten.

**Funktionen**
- [ ] Downloads: Fortschrittsanzeige und Abbrechen (wry/Tauri 2 bietet im `on_download`-Handler weder Fortschritt noch Abbruch – Linux ggf. über WebKit-FFI/`received-data`; Windows/macOS-Lösung untersuchen). Nachfrage bei gefährlichen Typen prüfen.
- [ ] Echte verschachtelte Lesezeichen-Ordner; HTML-Import flacht derzeit auf den innersten Namen ab.
- [ ] Ressourcenmonitor-Panel (derzeit deaktiviert).
- [ ] Game-Mode-Durchsetzung (CPU-/Netzwerk-Limits, FPS-Overlay).
- [ ] Tab-Sleeping und Stummschalten für **Windows/macOS** (WebView2 `IsMuted` / WKWebView-Äquivalent und Audio-Erkennung; derzeit nur Linux).
- [ ] Erweiterungen, Synchronisierung, Passwortmanager und Lizenzprüfung (derzeit kein Key-Check).
- [ ] Installer/Auto-Update und vollständige Windows/macOS-Funktionsunterstützung.

**CI / Qualitätssicherung**
- [x] CI-Grundworkflow mit Frontend-Build vor Rust-Checks: Commit `d866ebb` wurde auf Frontend, Windows, macOS und Ubuntu vollständig erfolgreich geprüft. Der neue Tab-Sleeping-Commit und diese Dokumentationsänderung benötigen noch ihren eigenen CI-Lauf.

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

- 17.12. (Schritt 16): `set_page_muted` (WebKitGTK `set_is_muted`, in `sync_pages` bei Änderung von `tab.is_muted`) und Tab-Sleeping: `Pages.{muted,last_active,sleeping}`, Hintergrund-Thread `sleep_idle_tabs` (alle 5–30 s … Ablauf `SLEEP_AFTER` = 10 min, nicht der aktive Tab, nie bei laufendem Ton – `page_plays_audio`, im Zweifel `true`). Schlafender Tab: Webview geschlossen, URL bleibt, beim Aktivieren neu geladen (Formulareingaben gehen verloren). Debug-Builds: `ANDROMEDA_SLEEP_SECS=15` zum Testen. **Live verifiziert:** Tab schlief ein (WebKit-Prozesse 3→2), Reload beim Zurückwechseln (Server-Log mit `Cache-Control: no-store`-Server), Stumm: WebKit meldet `is_muted` true/false. Offen: Game-Mode-Tabs ausdrücklich vom Einschlafen ausnehmen; Ton-Symbol bei laufendem Audio.


- 17.12. (Schritt 18): UI zeigt schlafende Tabs mit Mond-Symbol, dezenter Darstellung, Tooltip und zugänglicher Kennzeichnung. Der Rust-/TypeScript-IPC-Vertrag enthält `isSleeping`; die Desktop-Hülle ergänzt den Zustand sowohl nach normalen Host-Befehlen als auch unmittelbar nach dem Einschlafen. Noch nicht auf echter GUI verifiziert.

- 17.12. (Schritt 19): Angeheftete Tabs sind vom automatischen Tab-Sleeping ausgenommen. Der Sleep-Entscheider prüft neben aktivem Tab und Audiowiedergabe auch `is_pinned`; Unit-Test deckt die Ausnahme ab.

- 17.12. (Schritt 20): CI korrigiert: Jeder Rust-Matrix-Job installiert Node 24, führt `npm ci` und `npm run build` aus, bevor `cargo check` läuft. Ursache des macOS-Fehlers war `tauri::generate_context!()` mit fehlendem `dist/desktop`. Windows/macOS-Checks waren dadurch ebenfalls gefährdet. Änderung wartet noch auf einen vollständigen CI-Lauf.


## Schritt 21 – Stummgeschaltete Tabs sichtbar machen (17.12.2026)
- [x] Tabs zeigen jetzt ein Lautlos-Symbol, wenn der jeweilige Tab stummgeschaltet ist.
- [x] Tooltip und barrierefreier Name nennen den Stummschaltungsstatus; der Hinweis bleibt auch bei schlafenden Tabs erhalten.
- [x] Vorhandene `setMuted`-Funktion der aktiven Tab-Leiste bleibt unverändert; die Tab-Anzeige nutzt ausschließlich den bereits synchronisierten `isMuted`-Status.
- [x] CI-Lauf für den aktuellen Branch vollständig erfolgreich (Run 50243753424: Frontend, Ubuntu, macOS, Windows).


## Schritt 22 – Fail-closed-Schutzregel automatisiert abgesichert (17.12.2026)
- [x] Host-Test ergänzt: Nur die Shields-Stufe „Strikt“ aktiviert das Fail-closed-Verhalten.
- [x] Test prüft Standard, Strikt, Aus und die Rückkehr zu Standard.
- [x] CI-Ergebnis erfolgreich (Run 50243753424: alle vier Jobs grün).
- [ ] Native Fehlerpfade auf Linux sowie die noch offenen Windows-/macOS-Schutzadapter weiter prüfen.


## Schritt 23 – Tab-Statusanzeigen kombinierbar gemacht (17.12.2026)
- [x] Pin-, Schlaf- und Stummschaltungsindikatoren werden unabhängig voneinander gerendert.
- [x] Ein angehefteter und schlafender Tab zeigt jetzt beide Zustände gleichzeitig; Stummschaltung bleibt zusätzlich sichtbar.
- [x] CI für die kombinierte Tab-Anzeige und den Fail-closed-Test erfolgreich (Run 50243753424).


## Schritt 24 – Strikter Shields-Modus bei nativen Fehlern abgesichert (17.12.2026)
- [x] Linux: Scheitert bereits der Zugriff auf die native Webview beim Einrichten des Filters, bleibt die Seite im strikten Modus auf `about:blank`.
- [x] Linux: Außerhalb des strikten Modus wird die zurückgestellte Zielnavigation bei einem Setup-Fehler nicht dauerhaft verschluckt.
- [x] Windows/macOS: Wenn für die aktuelle Website aktive Strikt-Regeln gelten, startet die Webview zunächst leer. Da der native Filter dort noch fehlt, wird die Seite nicht ungefiltert geladen.
- [x] Pro Website deaktivierte Shields bleiben von dieser Strikt-Sperre ausgenommen; ohne aktive Regeln wird nicht künstlich blockiert.
- [x] CI erfolgreich (Run 50243753424); native Windows-/macOS-Filterimplementierung bleibt eine eigene offene Aufgabe.


## Änderungsschritt 25 – Plattformübergreifende Berechtigungssperre (17.12.2026)

- Die bisherige Linux-spezifische WebKitGTK-Berechtigungsbehandlung und der leere Windows/macOS-Stub wurden entfernt.
- Jede Tab-Webview erhält bereits beim Erzeugen `.on_permission_request(|_, _| PermissionResponse::Deny)`.
- Tauri 2.13.0 setzt dies nativ über WebView2 (Windows), WKUIDelegate (macOS) und WebKitGTK (Linux) um.
- Die Ablehnung erfolgt vor dem Start der Webview-Navigation und vermeidet ein Zeitfenster ohne registrierten Handler.
- Der Handler lehnt alle von Tauri gemeldeten Web-Berechtigungsanfragen ab; keine Webseite kann Kamera, Mikrofon, Standort oder Benachrichtigungen über diese Anfrage-API freischalten.
- Hinweis: Bereits dauerhaft gespeicherte Berechtigungsentscheidungen in einem Webview-Profil werden laut Tauri nicht erneut an den Handler gemeldet. Die Profile müssen deshalb zusätzlich ohne persistente Freigaben getestet werden.
- CI-Korrektur: Nach Entfernen von `thiserror` aus `network-engine` wurde der Eintrag auch aus `Cargo.lock` entfernt, damit `cargo check --locked` reproduzierbar bleibt. Die anschließenden Matrix-Läufe sind grün.


## Schritt 26 – Spieleseiten vom Tab-Sleeping ausnehmen (18.12.2026)

- [x] Der Sleeping-Entscheider erkennt Spieleseiten mit derselben zentralen `game_engine::is_game_site`-Erkennung, die auch den automatischen Game Mode steuert.
- [x] Erkannte Spieleseiten bleiben auch als inaktive Hintergrund-Tabs geladen; normale Tabs behalten das bisherige 10-Minuten-Verhalten.
- [x] Unit-Test ergänzt: Ein ansonsten schlafberechtigter Tab wird bei gesetztem Game-Tab-Merkmal nicht geschlossen.
- [x] CI vollständig erfolgreich (Run 50243753424: Frontend, Ubuntu, macOS, Windows).
- [ ] Live-Test mit einer erkannten Spieleseite und einem normalen Hintergrund-Tab durchführen.


## Schritt 27 – Plattformfilter: API-Prüfung und Implementierungsplan (18.12.2026)

- [x] CI-Stand: Run 50246977969 für Commit `833c9a38` ist in Frontend, Ubuntu, macOS und Windows erfolgreich.
- [x] macOS-API verifiziert: `WKContentRuleListStore` kompiliert und speichert Content-Rule-Listen; die Regeln werden pro Webview über `WKUserContentController.addContentRuleList` aktiviert. Das ist derselbe JSON-Regelansatz wie beim bestehenden Linux-Filter, benötigt aber einen eigenen Objective-C-Runtime-Adapter (z. B. `objc2-web-kit`) und Main-Thread-/Lebensdauerbehandlung.
- [x] Windows-API verifiziert: WebView2 löst `WebResourceRequested` nur für zuvor registrierte URL-/Resource-Context-Filter aus. Der Handler kann die angeforderte Ressource über die Response-API ersetzen bzw. blockieren. Für die Andromeda-Logik müssen ResourceContext, Request-URL und First-Party-/Referer-Kontext sauber auf `network-engine` abgebildet werden.
- [ ] macOS-Adapter in `native/webkit-filter` implementieren und mit frischen/persistierten Profilen testen.
- [ ] Windows-Adapter in `native/webkit-filter` implementieren; Event-Handler-Lebensdauer, COM-Fehlerpfade und Blockantwort testen.
- [ ] Auf beiden Plattformen Standard/Strikt/Aus, pro-Seite-Ausnahme, Redirects und Unterressourcen live testen.

API-Referenzen:
- Apple: https://developer.apple.com/documentation/webkit/wkcontentruleliststore
- Apple: https://developer.apple.com/documentation/webkit/wkusercontentcontroller/add(_:)
- Microsoft: https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/winrt/microsoft_web_webview2_core/corewebview2
- Rust: https://docs.rs/webview2-com/0.39.1/webview2_com/struct.WebResourceRequestedEventHandler.html
- Rust: https://docs.rs/objc2-web-kit/latest/objc2_web_kit/struct.WKUserContentController.html


## Schritt 28 – WebKit-Regelumfang regressionssicher geprüft (18.12.2026)

- [x] Neuer Test in `network-engine` prüft, dass Standard-Regeln keine Dokumentnavigationen blockieren.
- [x] Der Test prüft zusätzlich, dass Strikt eine Drittanbieter-Blockregel mit den vorgesehenen Ressourcentypen einschließlich Skripten und Dokumenten ergänzt.
- [x] Die zusätzlichen Strikt-Regeln ersetzen die bestehenden Standardregeln nicht.
- [x] CI-Lauf 50246977969 für Commit `833c9a38`: Frontend, Rust/Ubuntu, Rust/Windows und Rust/macOS erfolgreich.
- [ ] Native Filteradapter für Windows und macOS implementieren; dieser Test deckt nur die gemeinsame Regelgenerierung ab.
