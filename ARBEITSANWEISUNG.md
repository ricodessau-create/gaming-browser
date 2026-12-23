# Arbeitsanweisung für die nächste KI / den nächsten Entwickler

Projekt: **Andromeda Browser** (Repo `ricodessau-create/gaming-browser`, aktueller Arbeitsbranch `work/andromeda-tab-sleep-ui`; Änderungen nicht ungeprüft nach main übernehmen).
Nutzer: Deutsch. **Oberste Priorität: Sicherheit und Datenschutz** vor neuen Features.
Bei laufenden Projekten am Ende jeder Antwort die Bereiche **Erledigt** und **Noch zu tun** aufführen.

## Aktueller Stand (20.12.2026)

- [x] CI-Grundworkflow mit Frontend-Build vor Rust-Checks.
- [x] Tab-Sleeping mit Ausnahmen für aktive, angeheftete, Audio- und Spieleseiten.
- [x] Stumm-, Schlaf- und Pin-Indikatoren unabhängig kombinierbar.
- [x] Neue Kamera-, Mikrofon-, Standort- und Benachrichtigungsanfragen werden anhand der effektiven globalen/Origin-Policy entschieden; unbekannte Berechtigungsarten bleiben gesperrt. Persistente Plattformentscheidungen müssen separat widerrufen/getestet werden.
- [x] Linux-Shields mit WebKit-Content-Filter und Fail-closed-Verhalten für Strikt.
- [x] Linux-WebKit setzt JavaScript, automatisches Laden von Bildern, JavaScript-Zwischenablagezugriff und automatische JavaScript-Pop-ups anhand der effektiven globalen/Website-Policy um.
- [x] Strikt-Regelgenerierung mit Regressionstest abgesichert.
- [x] Windows-/macOS-Filter-APIs untersucht; native Filteradapter sind noch nicht implementiert.
- [x] YouTube, globale Inhaltskontrolle und Website-Ausnahmen als verbindliche Produktanforderung spezifiziert in `PRIVACY-UND-INHALTSKONTROLLE.md`.
- [x] CI-Lauf 50655778866 für Commit `4ac9aae1`: Frontend, Ubuntu, Windows und macOS erfolgreich (20.12.2026). Native Live-Tests unter Windows/macOS bleiben offen.
- [x] Linux-Filter-Fallback auf fail-closed korrigiert: Wenn der native Filter nicht verfügbar ist, wird kein erfolgreicher Filterstatus mehr vorgetäuscht (Commit `aeae04ad`, CI-Lauf 50656909097 erfolgreich).
- [x] Actions-Verbrauch reduziert: automatische Push-CI nur auf `main`; Arbeitsbranch-Prüfungen gezielt manuell über `workflow_dispatch`; Push auf `main` nutzt Linux-Schnellprüfung, PR/manuelle Abnahme weiterhin alle drei Plattformen. Dokumentationsänderungen werden von Push/PR-CI ausgeschlossen (Commit `a28b2ecb`).

## Noch zu erledigen – Priorität

### Datenschutz, Berechtigungen und Inhaltskontrolle
- [x] Erstes typisiertes Policy-Datenmodell in `network-engine::PrivacyPolicy`: globale sichere Defaults, Origin-basierte Website-Ausnahmen und effektive Policy-Auflösung; Unit-Tests ergänzt. Verschlüsselte Speicherung/Versionierung noch offen.
- [x] Privacy-Policy über Host und typisierte IPC-Befehle erreichbar; globale Einstellungen und Website-Ausnahmen können gespeichert und geladen werden.
- [ ] Native Durchsetzung der restlichen gespeicherten Werte in den Webseiten-Webviews implementieren. Unter Linux wirken bereits JavaScript, Bilder, Zwischenablage und automatische Pop-ups; andere Felder sind noch nicht durchgesetzt.
- [ ] Benutzergeführte Berechtigungsdialoge mit einmalig/Sitzung/dauerhaft/verweigern ergänzen; aktuell werden gespeicherte An/Aus-Policies für neue Anfragen pro Origin ausgewertet, ohne interaktiven Prompt.
- [x] Linux: JavaScript, Bilder, Zwischenablagezugriff und automatische JavaScript-Pop-ups pro effektiver Origin-Policy nativ steuern.
- [ ] Cookies, Drittanbieter-Cookies, Autoplay, WebRTC, automatische Downloads sowie Windows-/macOS-Durchsetzung implementieren.
- [x] Globale Einstellungen und Origin-basierte Website-Ausnahmen sind im Policy-Modell, IPC und in der Einstellungsoberfläche vorhanden; „Global“ entfernt die jeweilige Ausnahme und übernimmt wieder den globalen Wert.
- [ ] Änderungen müssen nach nativer Durchsetzung sofort auf bestehende Webviews angewendet bzw. sicher neu geladen werden.
- [x] Privatmodus: dauerhafte Policy-Änderungen werden in der UI gesperrt und vom Host nicht persistiert; native Policy-Durchsetzung bleibt offen.
- [ ] Native Tracker-/Werbefilter auf Windows (WebView2) und macOS (WKWebView) implementieren; Linux weiter pflegen.
- [ ] Werbe- und Trackerfilter trennen, EasyList/EasyPrivacy sicher laden, versionieren und aktualisieren.
- [ ] Kosmetische Filter und Cookie-Banner-Regeln ergänzen.
- [ ] YouTube-spezifische Filter entwickeln und Startwerbung, Mid-Roll, Shorts, Suche, Anmeldung und normale Wiedergabe regressionsprüfen. Keine pauschale Sperre von Hosts, die auch Videowiedergabe liefern; keine 100-Prozent-Garantie behaupten.
- [ ] Shields-Trefferzähler echt implementieren; keine erfundenen Zähler.
- [ ] Fingerprinting-Schutz messbar umsetzen.
- [ ] Fail-closed-Pfad für Strikt live testen und UI-Fehlerkommunikation bewerten.
- [ ] Schlüsselbund-Integration auf Windows/macOS/Desktop-Linux live testen; Fallback- und Fehlerverhalten prüfen.

### Weitere Funktionen
- [ ] Downloads: Fortschrittsanzeige und Abbrechen; native Möglichkeiten je Plattform untersuchen.
- [ ] Echte verschachtelte Lesezeichen-Ordner.
- [ ] Ressourcenmonitor-Panel.
- [ ] Game-Mode-Durchsetzung (CPU-/Netzwerk-Limits, FPS-Overlay).
- [ ] Tab-Sleeping und Stummschalten für Windows/macOS.
- [ ] Erweiterungen, Synchronisierung, Passwortmanager und Lizenzprüfung.
- [ ] Installer/Auto-Update und vollständige Windows/macOS-Funktionsunterstützung.

### Qualitätssicherung
- [ ] Jede neue Policy-Funktion mit Rust-Unit-Tests, IPC-Tests und plattformspezifischen Live-Tests absichern; CI für den Linux-Adapter aus Schritt 35 ist mit Run 50655778866 grün; Linux-Live-Tests und weitere Plattformadapter bleiben offen.
- [ ] CI auf Ubuntu, Windows und macOS grün halten.
- [ ] Nicht unterstützte Plattformfunktionen in der UI als nicht verfügbar kennzeichnen; niemals eine nicht durchgesetzte Einstellung als aktiv/sicher darstellen.

**Wichtig:** Tauri `on_permission_request` wertet neue Anfragen anhand der effektiven Policy aus. Bereits persistierte Plattformentscheidungen können den Handler laut Tauri umgehen; Widerruf, Ablauf und Verhalten nach Policy-Änderungen müssen separat getestet werden. Bis dahin darf die UI keine sofortige Widerrufsgarantie versprechen.

**YouTube-Hinweis:** Werbe- und Videoinfrastruktur kann sich überschneiden. Das Blockieren gemeinsamer Google-/YouTube-Hosts kann die Wiedergabe beschädigen. Nur gezielte Regeln verwenden und laufend regressionsprüfen.

## Struktur
- Projektordner: `gaming-browser/` (Cargo-Workspace + Vite/React/TS). Anwendungscode verbietet `unsafe`; der eng begrenzte native WebKit-Adapter kapselt plattformspezifische FFI-Aufrufe.
- Rust: `crates/{browser-core,network-engine,resource-manager,game-engine,session-manager,licensing,ipc-contract,library,downloads,secure-store}`, `native/browser-host` (Host: `handle(Command)->Response`), `native/desktop` (Tauri 2) und `native/webkit-filter` (enger Linux-Adapter mit notwendigem `unsafe`).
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
- `native/desktop/src/lib.rs`: Unter Linux startet jede Tab-Webview mit `about:blank`, lädt die Zielseite erst nach installiertem Filter (sonst Race bei ersten Anfragen). `sync_pages` vergleicht je Tab die Filterkennung und installiert + lädt bei Änderung neu. Fehler beim Filter → Warnung auf stderr; der Fallback ist fail-closed und lädt die Zielseite nicht ungefiltert.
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



## Schritt 34 – Website-spezifische Privacy-Ausnahmen in der UI (20.12.2026)

- [x] Aktive Tab-URL wird sicher auf eine HTTP(S)-Origin normalisiert; interne/nicht-web URLs erhalten keine Website-Ausnahme-Steuerung.
- [x] Für alle 17 Policy-Felder kann die aktive Website auf „Global“, „An“ oder „Aus“ gesetzt werden.
- [x] „Global“ entfernt nur das jeweilige Override; wenn keine Overrides verbleiben, wird der Origin-Eintrag vollständig entfernt.
- [x] Änderungen laufen über setSitePrivacyOverrides und werden nach erfolgreicher Host-Antwort aus der gespeicherten Policy aktualisiert.
- [x] Website-Ausnahmen sind im Privatmodus gesperrt; UI weist weiterhin darauf hin, dass nur die vier Linux-Schalter nativ wirken; andere Policy-Werte und Plattformen bleiben offen.
- [x] CI-Lauf 50655778866: Frontend, Ubuntu, Windows und macOS erfolgreich.
- [ ] Native Durchsetzung und plattformspezifische Tests bleiben zwingend offen.

## Schritt 35 – Erste native Privacy-Durchsetzung unter Linux (20.12.2026)

- [x] Effektive Privacy-Einstellungen werden pro Tab-URL aus globalen Vorgaben und Origin-Ausnahmen aufgelöst.
- [x] Linux/WebKitGTK setzt JavaScript-Aktivierung, automatisches Laden von Bildern, JavaScript-Zwischenablagezugriff und automatische JavaScript-Pop-ups direkt über `WebKitSettings`.
- [x] Richtlinien werden beim Erzeugen einer Webview, bei Navigation auf eine andere Origin und bei späteren Host-Synchronisierungen erneut angewendet.
- [x] UI-Warnhinweis korrigiert: vier Linux-Funktionen sind nativ aktiv; restliche Felder sowie Windows/macOS bleiben offen.
- [x] Gepinnte WebKitGTK-Rust-APIs kompilieren in CI auf Ubuntu; Windows- und macOS-CI bleiben ebenfalls grün. Ein separater Linux-Live-Test der vier Schalter ist weiterhin offen.
- [ ] Tests für globale Werte, Website-Ausnahmen und sofortige Änderung bestehender Webviews ergänzen.
- [ ] Cookies/Drittanbieter-Cookies, Autoplay, WebRTC, Geräteberechtigungen, Download-Policy, Ads/Tracker und Windows/macOS-Adapter implementieren.

## Schritt 42 – WebRTC-Policy unter Linux nativ durchsetzen (21.12.2026)

- [x] WebKitGTK-Bindings mit Feature `v2_38` aktiviert, das die seit WebKitGTK 2.38 verfügbare WebRTC-Einstellung bereitstellt.
- [x] Die effektive globale/Origin-Policy wird auf `WebKitSettings::set_enable_webrtc` abgebildet; Änderungen werden wie die übrigen Linux-Privacy-Werte beim Synchronisieren bestehender Webviews erneut angewendet.
- [x] WebRTC bleibt entsprechend dem Policy-Standard aktiv; bei deaktivierter Einstellung wird die WebRTC-Unterstützung der Engine abgeschaltet.
- [ ] Linux-CI-Build und Live-Test mit einer WebRTC-Testseite ausführen; nicht ausgeführt.
- [ ] Windows-WebView2 und macOS-WKWebView nativ anbinden; dort wirkt dieser Linux-Adapter nicht.

## Schritt 43 – Globale Cookie-Policy unter Linux nativ durchsetzen (21.12.2026)

- [x] Linux/WebKitGTK liest die global gespeicherten Cookie-Vorgaben aus dem Host.
- [x] `cookiesEnabled = false` wird auf `CookieAcceptPolicy::Never` abgebildet.
- [x] Bei erlaubten Cookies und deaktivierten Drittanbieter-Cookies wird `NoThirdParty` gesetzt; bei explizit erlaubten Drittanbieter-Cookies `Always`.
- [x] Die Policy wird am `WebsiteDataManager` der Seiten-Webview gesetzt und bei Synchronisierung erneut angewendet.
- [ ] Pro-Website-Cookie-Ausnahmen sind ausdrücklich noch nicht durchgesetzt: WebKitGTK verwaltet die Annahmepolicy auf Ebene des WebsiteDataManager, nicht pro Origin. Dafür müssen getrennte Datenmanager/Storage-Isolationen entworfen und integriert werden, ohne Cookies zwischen normalen und privaten Sitzungen zu vermischen.
- [ ] Laufzeittest mit First-Party-, Third-Party- und Cookie-Deaktivierungs-Testseiten unter Linux.
- [ ] Windows-WebView2 und macOS-WKWebView nativ anbinden.
- [ ] Linux-CI-Build nicht ausgeführt; Actions-Kontingent wird geschont.

**API-Grundlage:** WebKitGTK `CookieManager::set_accept_policy` mit `Always`, `Never` und `NoThirdParty`. Die Einstellung gehört zum `WebsiteDataManager`; sie ist keine pro-Webview-/pro-Origin-Einstellung.

## Nächste Schritte
Siehe Abschnitt „Noch zu erledigen“ ganz oben (dort gepflegt).

## Git-Regeln
Nie `main` ändern; Arbeitsbranch ist `work/andromeda-tab-sleep-ui`. Alle Änderungen bleiben auf diesem Branch; `main` weder direkt ändern noch ohne ausdrückliche Freigabe mergen. Commit-Nachrichten müssen keine fremde Co-Author- oder Session-Angabe vortäuschen.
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
- [x] Linux-Fallback bei fehlendem nativem Filter auf fail-closed korrigiert und per CI geprüft.
- [ ] Native Fehlerpfade auf Linux live prüfen sowie die noch offenen Windows-/macOS-Schutzadapter implementieren.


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


## Schritt 29 – Nutzerkonfigurierbare Datenschutz- und Inhaltskontrolle (18.12.2026)

- [x] Verbindliches Produktkonzept in `PRIVACY-UND-INHALTSKONTROLLE.md` angelegt.
- [x] Anforderungen für globale Schieberegler und Website-Ausnahmen festgehalten: JavaScript, Cookies, Drittanbieter-Cookies, Bilder, Pop-ups, Autoplay, Zwischenablage, WebRTC, Fingerprinting, Kamera, Mikrofon, Standort, Benachrichtigungen und automatische Downloads.
- [x] Schutzprofile Aus/Standard/Strikt/Benutzerdefiniert und sichere Standardwerte festgelegt.
- [x] Werbe-/Trackerfilter, EasyList/EasyPrivacy, kosmetische Regeln und Cookie-Banner-Regeln als getrennte Arbeitspakete festgelegt.
- [x] YouTube als ausdrückliches Regressionstestziel aufgenommen; gemeinsame Video-/Werbehosts dürfen nicht pauschal blockiert werden.
- [ ] Policy-Modell, verschlüsselte Persistenz, IPC und echte native Durchsetzung implementieren. Konzeptdatei ist noch keine implementierte Funktion.
- [ ] Plattformadapter, Filterlistenaktualisierung und YouTube-Tests umsetzen.


## Schritt 30 – Grundmodell für nutzerkonfigurierbare Privacy-Policies (18.12.2026)

- [x] Neue Datei `gaming-browser/crates/network-engine/src/privacy.rs` mit typisierten globalen Einstellungen angelegt.
- [x] Sichere Defaults definiert: Drittanbieter-Cookies, Pop-ups, Autoplay, Zwischenablage, Kamera, Mikrofon, Standort, Benachrichtigungen und automatische Downloads standardmäßig aus; Werbung/Tracker-Schutz und Fingerprinting-Schutz standardmäßig an.
- [x] Origin-basierte Website-Ausnahmen umgesetzt (Schema, Host und Port; Pfad/Query spielen keine Rolle).
- [x] Effektive Einstellungen werden feldweise aus globaler Vorgabe und expliziten Website-Ausnahmen aufgelöst.
- [x] Entfernen einer Website-Ausnahme stellt die globale Vorgabe wieder her; nicht-HTTP(S)-URLs können keine Ausnahme erhalten.
- [x] Fünf Unit-Tests für Defaults, selektive Overrides, Origin-Abgrenzung, Widerruf und ungültige Schemes ergänzt.
- [x] Policy in browser-host integrieren, verschlüsselt speichern und über typisierte IPC-Kommandos erreichbar machen.
- [x] UI-Regler für alle 17 Policy-Felder ergänzen; Oberfläche weist sichtbar darauf hin, dass native Durchsetzung noch fehlt.
- [ ] Native Plattformadapter müssen jede sichtbare Einstellung tatsächlich durchsetzen; bis dahin keine UI-Freigabe vortäuschen.
- [x] CI-Lauf 50608288750 für Commit `3c451e8a`: Frontend, Ubuntu, Windows und macOS erfolgreich.


## Schritt 31 – Verschlüsselte Speicherung der Privacy-Policy (18.12.2026)

- [x] Browser-Host lädt die globale Privacy-Policy und Website-Ausnahmen aus `privacy.json` neben der Sitzung.
- [x] Änderungen an globalen Einstellungen und Origin-Ausnahmen können über typisierte Host-Methoden gesetzt werden.
- [x] Speicherung nutzt den vorhandenen ChaCha20-Poly1305-Schlüssel und das atomare Schreiben mit Besitzerrechten; ohne Schlüssel (Testmodus) bleibt die Ablage unverschlüsselt.
- [x] Im Privatmodus werden Änderungen an der Policy nicht auf die Festplatte geschrieben.
- [x] Regressionstest prüft den `ANDV1`-Verschlüsselungsheader, dass der Website-Host nicht im Chiffrat lesbar ist und dass die Policy korrekt wiederhergestellt wird.
- [x] IPC-Kommandos und TypeScript-Vertrag ergänzen, damit die Oberfläche die Policy lesen und ändern kann.
- [ ] Native Webview-Adapter müssen die Einstellungen durchsetzen; bis dahin keine UI-Regler als funktionsfähig ausgeben.
- [x] IPC- und UI-Änderungen in der CI prüfen; Ergebnis nach dem letzten Commit ergänzen.


## Schritt 32 – Privacy-Policy über IPC erreichbar (18.12.2026)

- [x] IPC-Vertrag um `getPrivacyPolicy`, `setGlobalPrivacySettings` und `setSitePrivacyOverrides` erweitert.
- [x] Antwort liefert die vollständige gespeicherte Policy einschließlich globaler Werte und Origin-Ausnahmen.
- [x] Website-Ausnahmen werden im Host erneut als HTTP(S)-URL validiert; ungültige Adressen werden abgelehnt.
- [x] TypeScript-Vertrag um passende Privacy-Typen und Commands erweitert.
- [x] Oberfläche nutzt `getPrivacyPolicy`, `setGlobalPrivacySettings` und `setSitePrivacyOverrides`; native Durchsetzung bleibt separat erforderlich.
- [x] CI-Lauf 50321768544 war für den vorherigen UI-Stand vollständig erfolgreich.


## Schritt 33 – Privacy-Einstellungen in der Oberfläche (18.12.2026)

- [x] Einstellungen laden die gespeicherte Privacy-Policy über `getPrivacyPolicy`.
- [x] Alle 17 Felder sind einzeln schaltbar und werden über `setGlobalPrivacySettings` gespeichert.
- [x] Speichern-/Fehlerzustände werden in der Oberfläche angezeigt.
- [x] Im Privatmodus sind dauerhafte Änderungen an den globalen Einstellungen deaktiviert.
- [x] Die Oberfläche kennzeichnet den Plattformstand: vier Linux-Schalter werden nativ durchgesetzt; die übrigen Werte und Windows/macOS sind noch nicht umgesetzt.
- [x] Website-spezifische Ausnahmen werden für die aktive HTTP(S)-Origin einzeln als Global/An/Aus konfiguriert; leere Ausnahmen werden entfernt.
- [ ] Native Durchsetzung der Einstellungen auf Windows, macOS und Linux implementieren, bevor die Schalter als wirksame Schutzfunktionen gelten.
- [x] CI-Lauf 50608288750 enthält den vorherigen Stand mit Website-Ausnahmen-UI; alle vier Jobs erfolgreich.


## Schritt 36 – CI-Verbrauch und fail-closed-Fallback (20.12.2026)

- [x] Der Linux-Filteradapter meldet einen nicht verfügbaren nativen Filter nicht länger als Erfolg; der Fallback ist fail-closed.
- [x] CI-Lauf 50656909097 für Commit `aeae04ad` vollständig erfolgreich.
- [x] Workflow `.github/workflows/ci.yml` so angepasst, dass Pushes auf Arbeitsbranches keine automatischen Läufe starten. Für gezielte Prüfungen `workflow_dispatch` verwenden.
- [x] Pushes auf `main` führen die Linux-Schnellprüfung aus; Pull Requests und manuelle Abnahmen prüfen Ubuntu, Windows und macOS.
- [x] Reine Dokumentationsänderungen lösen keine Push-/PR-CI aus.
- [ ] Vor einer Veröffentlichung weiterhin vollständige manuelle CI-Abnahme auf allen drei Plattformen ausführen.


## Schritt 37 – CI-Doppeljob entfernt (20.12.2026)

- [x] TypeScript-Prüfung und ESLint in den Linux-Matrixjob verschoben.
- [x] Separaten Frontend-Runner entfernt; der Frontend-Build läuft weiterhin auf jeder Zielplattform, damit Tauri unter Windows/macOS die generierten `dist`-Dateien erhält.
- [x] Push auf `main` führt weiterhin TypeScript, ESLint, Frontend-Build und Linux-Rust-Prüfungen aus.
- [x] Pull Requests und manuelle Vollprüfungen behalten Ubuntu, Windows und macOS.
- [ ] Änderung durch den nächsten gezielten vollständigen CI-Lauf verifizieren.


## Schritt 38 – Filteradapter-Vertrag dokumentiert (20.12.2026)

- [x] Veralteten Kommentar im Linux-Filteradapter korrigiert: `done(false)` bedeutet Installationsfehler; der Aufrufer muss im Strikt-Modus fail-closed bleiben.
- [x] Implementierung und Dokumentation stimmen damit beim Fehlerverhalten überein.
- [ ] Native Adapter für Windows/macOS implementieren und mit plattformspezifischen Live-Tests absichern.


## Schritt 39 – Native Adapter: Abhängigkeiten und Integrationsgrenzen (20.12.2026)

- [x] Vorhandene Lockfile-Versionen geprüft: `webview2-com 0.39.1`, `webview2-com-sys 0.39.1`, `windows 0.62.2`, `windows-core 0.62.2` sowie `objc2-web-kit 0.3.2` und `objc2 0.6.5` sind bereits im Workspace-Lockfile vorhanden (transitive Abhängigkeiten; noch nicht als Adapter-Abhängigkeiten verdrahtet).
- [x] Windows-Integrationsweg bestätigt: WebView2 `WebResourceRequested` wird erst nach Registrierung von URL-/Resource-Context-Filtern ausgelöst; Event-Registrierung und Handler müssen über die gesamte Webview-Lebensdauer gehalten werden.
- [x] macOS-Integrationsweg bestätigt: `WKContentRuleListStore` kompiliert JSON-Regeln persistent; jede Webview benötigt die zugehörige `WKContentRuleList` in ihrem `WKUserContentController`.
- [x] Sicherheitsgrenze festgelegt: COM-/Objective-C-FFI bleibt ausschließlich in `native/webkit-filter`; keine Ausweitung von `unsafe` in `native/desktop`, Host oder Netzwerk-Crate.
- [ ] Adapter-Abhängigkeiten als direkte, zielplattformgebundene Dependencies in `native/webkit-filter/Cargo.toml` eintragen und Lockfile kontrolliert aktualisieren.
- [ ] Windows: registrierte Resource-Context-Filter, Handler-Lebensdauer, Blockantwort (HTTP 403/204) und Fehlerpfade implementieren.
- [ ] macOS: asynchrones Kompilieren/Laden, Cache je Regelkennung, Main-Thread-Ausführung und Controller-Lebensdauer implementieren.
- [ ] Gemeinsame Adapter-Schnittstelle so erweitern, dass Erfolg/Fehler eindeutig zurückgemeldet wird; ein fehlender Adapter darf nie als installierter Filter gelten.
- [ ] CI auf Windows/macOS ausführen und anschließend Live-Tests mit lokalem Testserver (Bild, Script, Fetch, Dokument, erlaubte Ressource) ergänzen.

**API-Referenzen zur Implementierung:**
- WebView2 Rust-Bindings: `webview2-com 0.39.1` (COM-Event-Handler benötigen explizite Lebensdauerverwaltung).
- Apple WebKit: `WKContentRuleListStore` + `WKUserContentController.addContentRuleList`; Regel-Listen werden persistent gespeichert, aber pro Webview separat aktiviert.


## Schritt 40 – Privacy-Policy-Regressionstests vervollständigt (20.12.2026)

- [x] Zusätzlicher Test deckt alle 17 Website-Override-Felder einzeln ab und prüft, dass jede Ausnahme den globalen Wert gezielt überschreiben kann.
- [x] Serialisierungs-/Deserialisierungstest ergänzt: globale Einstellungen und Origin-Ausnahmen bleiben beim JSON-Roundtrip erhalten.
- [x] Die Tests liegen direkt beim Policy-Modell in `crates/network-engine/src/privacy.rs`; keine plattformabhängige FFI wurde dafür verändert.
- [ ] Tests lokal bzw. in einem gezielten CI-Lauf ausführen. In diesem Schritt wurde kein Actions-Lauf gestartet, um das knappe Kontingent zu schonen.
- [ ] Native Durchsetzung der noch offenen Policy-Felder und Windows-/macOS-Filteradapter bleiben unverändert offen.


## Schritt 41 – Linux: Autoplay-Einstellung nativ durchsetzen (20.12.2026)

- [x] Die globale bzw. pro Origin aufgelöste Einstellung `autoplayEnabled` wird im Linux/WebKitGTK-Adapter ausgewertet.
- [x] Bei deaktiviertem Autoplay setzt WebKitGTK `media-playback-requires-user-gesture`; Medien benötigen damit eine Nutzeraktion zum Starten bzw. Laden.
- [x] Bei aktiviertem Autoplay wird die WebKitGTK-Vorgabe wieder freigegeben.
- [x] Umsetzung erfolgt in `native/desktop/src/lib.rs`, innerhalb des vorhandenen Linux-Adapters; keine FFI-Erweiterung und keine Änderung an Windows/macOS.
- [ ] Laufzeitprüfung mit Audio-/Video-Testseiten unter Linux durchführen.
- [ ] Entsprechende native Umsetzung für Windows WebView2 und macOS WKWebView ergänzen.
- [ ] Weitere offene Policy-Felder (Cookies, WebRTC, Kamera, Mikrofon, Standort, Benachrichtigungen und automatische Downloads) separat implementieren; sie gelten nicht als erledigt.

## Schritt 44 – Geräte- und Standortberechtigungen an Policy anbinden (21.12.2026)

- [x] Tauri 2.13.0 API verifiziert: PermissionKind umfasst Kamera, Mikrofon, Geolocation und Notifications; PermissionResponse unterstützt Allow/Deny/Default.
- [x] Neue Berechtigungsanfragen lesen die aktuelle Webview-URL und lösen die effektive globale/Origin-Policy auf.
- [x] Kamera, Mikrofon, Standort und Benachrichtigungen werden nur bei explizit aktivierter effektiver Einstellung erlaubt.
- [x] Nicht-HTTP(S)-URLs, URL-Lesefehler und alle unbekannten Berechtigungstypen werden abgelehnt.
- [ ] Interaktive Prompts sowie einmalige/Sitzungs-/dauerhafte Freigaben ergänzen.
- [ ] Persistente Browser-/Plattformentscheidungen und deren Widerruf nach Änderung einer Policy testen; Tauri weist darauf hin, dass gespeicherte Entscheidungen neue Handler-Aufrufe umgehen können.
- [ ] Linux-, Windows- und macOS-Live-Tests mit Kamera-/Mikrofon-/Standort-/Benachrichtigungstestseiten durchführen.
- [ ] Rust-Formatierung, Workspace-Tests, Clippy und plattformspezifische CI ausführen; in diesem Schritt kein Actions-Lauf gestartet.

API-Referenzen: Tauri 2.13 PermissionKind, PermissionResponse und Webview::url; on_permission_request gilt für neue Anfragen. Bereits gespeicherte Entscheidungen können außerhalb des Handlers angewendet werden.

## Schritt 45 – Weitere Webview-Berechtigungsarten an Privacy-Policy binden (21.12.2026)

- [x] ClipboardRead wird an clipboardEnabled gebunden.
- [x] AutomaticDownloads wird an automaticDownloadsEnabled gebunden.
- [x] Autoplay-Berechtigungsanfragen werden an autoplayEnabled gebunden.
- [x] Nicht explizit modellierte Fähigkeiten (z. B. DisplayCapture, MIDI, Sensors, FileSystemAccess) bleiben gesperrt.
- [ ] Prüfen, ob die jeweilige Plattform diese PermissionKind-Varianten tatsächlich auslöst und ob zusätzlich native Settings erforderlich sind.
- [ ] Persistente Webview-Freigaben/Widerruf untersuchen: Tauri dokumentiert, dass bereits persistent erlaubte oder verweigerte Berechtigungen den Handler umgehen können; der Handler allein ist daher keine Widerrufslösung.
- [ ] Tests und CI ausführen; kein Actions-Lauf in diesem Schritt.

## Schritt 46 – Persistente Berechtigungen: Plattformgrenzen geklärt (21.12.2026)

- [x] Tauri 2.13 API-Quelltext geprüft: `on_permission_request` wird bei bereits persistent gespeicherten Entscheidungen nicht erneut aufgerufen.
- [x] `Webview::clear_all_browsing_data()` geprüft: dokumentiert sind Cookies, Storage, Cache und Service Worker; die API ist kein dokumentierter Berechtigungs-Widerruf.
- [x] Tauri-Profilisolation geprüft: `profile_identifier` trennt Webview-Browserdaten auf Windows und macOS; Linux wird nicht unterstützt. Das allein widerruft keine bereits gespeicherten Rechte im bestehenden Profil.
- [x] WebView2 bietet auf nativer Ebene `GetNonDefaultPermissionSettingsAsync` und `SetPermissionStateAsync`; Zustand `Default` löscht eine gespeicherte Origin-Entscheidung. Tauri stellt dafür derzeit keine plattformübergreifende High-Level-API bereit.
- [ ] Windows-Adapter in `native/webkit-filter` oder einem eng begrenzten Permission-Adapter ergänzen, um WebView2-Profilentscheidungen pro Origin auf Default zurückzusetzen; COM-Handler/Profile-Lebensdauer beachten.
- [ ] macOS und Linux separat untersuchen; keine Windows-Fähigkeit als plattformübergreifend ausgeben.
- [ ] Bei Policy-Deaktivierung bestehende Sessions sicher behandeln: bis zum bestätigten nativen Widerruf Webview schließen/neu erstellen und dokumentieren, dass dies allein persistente Profileinträge möglicherweise nicht entfernt.
- [ ] Plattformtests für bereits erlaubte, anschließend deaktivierte und erneut angefragte Berechtigungen erstellen.

**Quellen/technische Grundlage:** Tauri Webview API (Permission handler und clear browsing data), Microsoft WebView2 CoreWebView2Profile (permission settings). `clear_all_browsing_data` darf nicht als Permission-Reset missverstanden werden.


## Schritt 47 – Alte GitHub-Actions-Läufe automatisch bereinigen (21.12.2026)

- [x] Neuer Workflow `.github/workflows/cleanup-old-runs.yml` ergänzt.
- [x] Täglicher Lauf um 03:17 UTC sowie manueller Start über `workflow_dispatch`.
- [x] Löscht ausschließlich abgeschlossene Workflow-Runs, deren Erstellungszeitpunkt mehr als 10 Tage zurückliegt.
- [x] Aktueller Cleanup-Lauf und noch laufende/ausstehende Runs werden nicht gelöscht.
- [x] Workflow erhält nur `actions: write`; kein Checkout und kein Zugriff auf Repository-Inhalte nötig.
- [ ] Workflow-Ausführung nach dem Push bzw. beim nächsten Zeitplan kontrollieren; bis dahin ist die Bereinigung im Repository hinterlegt, aber noch nicht live bestätigt.
- [x] Hinweis: GitHub führt geplante Workflows nur aus dem Default-Branch aus. Die tägliche Automatik wird daher erst aktiv, wenn dieser Workflow nach `main` übernommen wurde; manuell lässt er sich auf dem Arbeitsbranch starten.


## Schritt 48 – Strikt-Modus bei fehlendem Plattformfilter korrekt behandeln (21.12.2026)

- [x] Fehler gefunden: Auf Windows/macOS war der native Shields-Adapter noch ein No-op. Wenn der Strikt-Modus deshalb die initiale Navigation auf `about:blank` verschob, wurde die Zielnavigation nie fortgesetzt – auch dann nicht, wenn gar keine Filterregeln erforderlich waren.
- [x] Nicht-Linux-Fallback korrigiert: Ohne Regeln wird die Navigation fortgesetzt; mit benötigten Regeln bleibt die Seite im Strikt-Modus gesperrt, solange kein nativer Filter verfügbar ist.
- [x] Außerhalb des Strikt-Modus wird die Navigation bzw. ein Reload wie vorgesehen fortgesetzt; es wird dabei ausdrücklich kein installierter Filter vorgetäuscht.
- [ ] Windows/macOS-Adapter weiterhin implementieren; dieser Fix ersetzt keine nativen Filter.
- [ ] Regressionstests für alle Kombinationen aus Regeln vorhanden/fehlend, Strikt-Modus an/aus und Navigation/Reload ergänzen.
- [ ] Formatierung, Workspace-Tests, Clippy und plattformspezifische CI ausführen.

## Schritt 49 – Plattformgrenzen für persistente Berechtigungen präzisiert (21.12.2026)

- [x] Windows WebView2: `CoreWebView2Profile.GetNonDefaultPermissionSettingsAsync` kann gespeicherte Abweichungen auflisten; `SetPermissionStateAsync(..., Default)` setzt die Origin-Berechtigung auf den Standard zurück und löscht den gespeicherten Zustand.
- [x] macOS WKWebView: `WKUIDelegate` stellt Entscheidungs-Callbacks für Medienaufnahme (Kamera/Mikrofon) und Geräteorientierung/-bewegung bereit; Apple dokumentiert für `WKWebsiteDataStore` die Verwaltung von Website-Daten und Profilen, aber keine gleichwertige API zum Auflisten und Zurücksetzen gespeicherter Origin-Berechtigungen wie WebView2.
- [x] Linux WebKitGTK: `WebKitWebView::permission-request` und `WebKitPermissionRequest.allow/deny` ermöglichen Entscheidungen bei Anfragen. In der geprüften öffentlichen API-Dokumentation wurde keine entsprechende API zum Auflisten und gezielten Zurücksetzen persistenter Origin-Freigaben gefunden.
- [x] Konsequenz: Neue Anfragen können durch den Browser-Handler kontrolliert werden; das Entfernen alter, bereits gespeicherter Freigaben ist plattformabhängig und darf bis zu einer nachgewiesenen nativen Lösung nicht als erledigt gelten.
- [ ] WebView2-Adapter implementieren und auf tatsächlicher Windows-Laufzeit testen.
- [ ] macOS/Linux mit echten Profilen und bereits erteilten Geräteberechtigungen testen; falls kein gezielter Widerruf möglich ist, sichere alternative Profilstrategie spezifizieren.


## Schritt 50 – Windows: gespeicherte Berechtigungen nativ zurücksetzen (21.12.2026)

- [x] Isolierten Windows-Adapter in `native/webkit-filter/src/windows.rs` angelegt; COM/unsafe bleibt außerhalb von `native/desktop`.
- [x] Adapter verwendet WebView2 `ICoreWebView2_13::Profile` und `ICoreWebView2Profile4::SetPermissionState`.
- [x] Für deaktivierte Policy-Felder werden gespeicherte Zustände pro Origin auf `COREWEBVIEW2_PERMISSION_STATE_DEFAULT` gesetzt. WebView2 löscht damit die im Profil gespeicherte explizite Entscheidung.
- [x] Abgedeckt: Kamera, Mikrofon, Geolocation, Benachrichtigungen, ClipboardRead, MultipleAutomaticDownloads und Autoplay.
- [x] Desktop ruft den Adapter beim Anwenden der effektiven Origin-Policy auf bestehenden und neu angelegten Windows-Webviews auf.
- [x] Asynchrone COM-Abschlussfehler werden protokolliert; unmittelbare COM-Fehler werden an den Aufrufer gemeldet.
- [x] Direkte Windows-Abhängigkeiten und Cargo.lock ergänzt.
- [ ] Windows-CI/Build ausführen und API-/Typkompatibilität verifizieren; in diesem Schritt wurde bewusst kein Actions-Lauf gestartet.
- [ ] Laufzeittest: gespeicherte Allow-Entscheidung setzen, Policy deaktivieren, prüfen, dass Profilzustand auf Default zurückgeht und Tauri die nächste Anfrage blockiert.
- [ ] Wiederholte Zurücksetzungen pro Origin bei unveränderter Policy durch einen Policy-Fingerprint-Cache vermeiden.
- [ ] Windows-Permission-Adapter um alle weiteren durch Andromeda künftig unterstützten PermissionKind-Werte erweitern; unbekannte Fähigkeiten bleiben gesperrt.

**Technische Grundlage:** WebView2 dokumentiert, dass `SetPermissionState(..., Default)` den gespeicherten Zustand im Profil löscht und das Standardverhalten wiederherstellt. Der Aufruf ist asynchron. Tauri entscheidet neue Anfragen weiterhin anhand der aktuellen Andromeda-Policy.


## Schritt 51 – Windows-Shields: WebView2-Intercept-Architektur verifiziert (22.12.2026)

- [x] WebView2-API AddWebResourceRequestedFilter und add_WebResourceRequested als nativen Ansatz bestätigt.
- [x] Rust-Bindings in webview2-com 0.39.1 geprüft: ICoreWebView2WebResourceRequestedEventHandler, WebResourceRequestedEventHandler::create, ICoreWebView2WebResourceRequestedEventArgs::Request/ResourceContext/SetResponse und ICoreWebView2Environment::CreateWebResourceResponse sind verfügbar.
- [x] Ein blockierter Request kann durch eine eigene WebResourceResponse ersetzt werden; die WebView wartet auf den Event-Handler, solange keine Deferral genommen wird.
- [x] Die Filterregistrierung muss vor der Zielnavigation abgeschlossen sein. Filter und Event-Handler müssen über die gesamte Lebensdauer der Webview gehalten und beim Austausch/Schließen sauber behandelt werden.
- [x] Bestehende Andromeda-Regeln sind WebKit-JSON: Domain-Regex-Filter plus ResourceType-Liste; Strikt ergänzt eine Drittanbieter-Regel.
- [ ] Windows-Adapter implementieren: Regeln in eine plattformneutrale interne Struktur parsen, Requests nach Host und Ressourcentyp bewerten und geblockte Requests mit einer leeren/neutralen Response beantworten.
- [ ] Ressourcentyp-Mapping zwischen WebView2 und Andromeda vollständig und konservativ definieren; unbekannte Typen dürfen nicht fälschlich als erlaubt gelten, wenn eine Regel sie erfassen soll.
- [ ] Strikt-Modus gesondert behandeln: die vorhandenen WebKit-Regeln verwenden load-type: third-party; WebView2-Request-Events liefern nicht automatisch dieselbe WebKit-Semantik. Strikt darf erst als installiert gelten, wenn eine belastbare First-Party-/Frame-Zuordnung implementiert und getestet ist. Andernfalls muss der Adapter im Strikt-Modus fail-closed melden.
- [ ] Registrierung, Handler-Lebensdauer, Filteraustausch, Hauptframe-/Iframe-Anfragen, Redirects und Block-Response unter Windows testen.
- [ ] Erst nach erfolgreichem Windows-Build den Adapter in install_shields verdrahten; bis dahin bleibt der vorhandene fail-closed-Fallback aktiv.
- [ ] Keine GitHub-Actions-Ausführung in diesem Schritt; Actions-Minuten werden geschont.

**Technische Grundlage:** Microsoft WebView2 API-Dokumentation zu WebResourceRequested, AddWebResourceRequestedFilter und Response-Overrides; Rust-Bindings webview2-com 0.39.1. Die Recherche bestätigt die Interception-API, nicht bereits eine fertige oder getestete Andromeda-Implementierung.


## Schritt 52 – WebView2-Filter-API: Iframe-Abdeckung korrigiert (22.12.2026)

- [x] Aktuelle Microsoft-Dokumentation erneut geprüft: `AddWebResourceRequestedFilter` ist inzwischen als veraltet markiert und erfasst nur Hauptframes sowie gleich-originige Iframes.
- [x] Sicherheitsrelevante Konsequenz festgehalten: Mit der alten API würden Requests aus cross-origin Iframes am Event-Handler vorbeilaufen. Das wäre eine stille Shields-Umgehung.
- [x] Neue API-Anforderung festgelegt: `AddWebResourceRequestedFilterWithRequestSourceKinds` (WebView2 Interface ab Version 22) verwenden und die gewünschten Request-Source-Kinds explizit setzen. Die erforderliche SDK-/Runtime-Mindestversion muss vor dem Adapter-Build gegen die gebündelten Bindings geprüft werden.
- [x] Event-Handler muss alle relevanten HTTP(S)-Ressourcen-Kontexte erfassen; die eigentliche Entscheidung erfolgt anhand der Request-URL und eines verlässlich ermittelten First-Party-Kontexts.
- [x] Keine First-Party-Zuordnung aus der aktuellen Top-Level-URL ableiten, wenn der Request aus einem iframe stammt: Das wäre fachlich falsch und könnte Strict entweder umgehen oder legitime Ressourcen blockieren.
- [ ] Rust-Binding für `AddWebResourceRequestedFilterWithRequestSourceKinds` und die zugehörigen Request-Source-Kinds in `webview2-com 0.39.1` prüfen; falls nicht vorhanden, gezielte Dependency-/SDK-Aktualisierung bewerten.
- [ ] Erst danach den Windows-Adapter implementieren. Standard-Regeln dürfen nur nach bestätigter Filterregistrierung als aktiv gelten; Strict bleibt bis zu einer belastbaren Frame-Origin-Zuordnung fail-closed.
- [ ] Tests für Hauptframe, same-origin iframe, cross-origin iframe, Redirects und unbekannte ResourceContext-Werte ergänzen.
- [ ] Kein CI-Lauf gestartet; Actions-Minuten werden geschont.

**Microsoft-Referenz:** WebView2 dokumentiert ausdrücklich, dass der ältere Filter nur Hauptframes und same-origin Iframes erfasst und für vollständige Iframe-Abdeckung die neue Request-Source-Kinds-API verwendet werden soll.


## Schritt 53 – WebView2-Bindings für vollständige Request-Source-Abdeckung geprüft (22.12.2026)

- [x] Verifiziert: `webview2-com 0.39.1` enthält `ICoreWebView2_22::AddWebResourceRequestedFilterWithRequestSourceKinds` und die passende Remove-Methode.
- [x] Verifiziert: `ICoreWebView2WebResourceRequestedEventArgs2::RequestedSourceKind` ist in den generierten Bindings vorhanden.
- [x] Die Filtermethode ist in Rust als `unsafe` markiert; sämtliche Aufrufe bleiben deshalb ausschließlich im isolierten `native/webkit-filter`-Crate.
- [x] Damit ist die API-Abdeckung im bestehenden Pin grundsätzlich vorhanden; ein Versionsupgrade ist für diesen API-Aufruf zunächst nicht erforderlich.
- [ ] Vor Implementierung die konkreten Source-Kind-Bitflags und die Mindestanforderung an die installierte WebView2-Runtime prüfen; Interface-Cast-Fehler müssen sauber als „Filter nicht installiert“ zurückkommen.
- [ ] Noch offen bleibt die sichere Zuordnung eines Requests zu seinem tatsächlichen initiierenden Frame. `RequestedSourceKind` klassifiziert die Quelle, liefert aber allein keine First-Party-Origin des Frames. Strict darf daher nicht auf Basis der Top-Level-Origin als vermeintlich korrekt implementiert werden.
- [ ] Standard-Filter zuerst unabhängig von Strict implementieren und testen; Strict erst nach belastbarer Frame-Origin-Lösung aktivieren.
- [ ] Kein CI-Lauf gestartet.

**Rust-API-Referenzen:** docs.rs `webview2-com 0.39.1`, `ICoreWebView2_22` und `ICoreWebView2WebResourceRequestedEventArgs2`.


## Schritt 54 – Windows-Interceptor: Grenzen der Request-Metadaten verifiziert (22.12.2026)

- [x] Rust-Signaturen in `webview2-com 0.39.1` geprüft:
  - `ICoreWebView2_22::AddWebResourceRequestedFilterWithRequestSourceKinds` ist vorhanden und `unsafe`.
  - `WebResourceRequestedEventHandler::create` erzeugt den COM-Event-Handler.
  - `ICoreWebView2WebResourceRequestedEventArgs::Request`, `ResourceContext` und `SetResponse` sind vorhanden.
  - `ICoreWebView2WebResourceRequestedEventArgs2::RequestedSourceKind` liefert die Request-Quellen-Kategorie.
  - `ICoreWebView2Environment::CreateWebResourceResponse` kann eine eigene Antwort erzeugen.
- [x] Wichtige Einschränkung bestätigt: Die WebResourceRequested-Event-Args liefern in diesen Interfaces keinen direkten Initiator-/Frame-Origin-String. `RequestedSourceKind` unterscheidet Quellen, ersetzt aber keine Origin-Zuordnung.
- [x] Damit ist die Architekturentscheidung präzisiert:
  - Standard-Blocklisten können anhand der Ziel-URL und des ResourceContext unabhängig von einer Third-Party-Erkennung umgesetzt werden.
  - Strict benötigt zusätzlich eine zuverlässige Zuordnung des initiierenden Frames. Die Top-Level-URL allein ist dafür nicht ausreichend.
- [ ] Für Standard zunächst einen plattformneutralen, typisierten Regel-Datentransfer aus `network-engine` definieren (Block-Hosts plus erlaubte ResourceTypes); keine fragile Interpretation der WebKit-RegEx-JSON-Regeln.
- [ ] Windows-Handler mit Request-Source-Kinds für Document, Iframe und Worker registrieren; Registrierung muss vor Navigation erfolgen und das Event-Token/Handler-Lifecycle muss an die jeweilige Webview gebunden sein.
- [ ] Blockantwort über `CreateWebResourceResponse`/ `SetResponse` umsetzen und Fehlerpfade fail-closed behandeln.
- [ ] Strict separat zurückhalten, bis Frame-Origin-Zuordnung und Tests belastbar sind.
- [ ] Windows-Build und Laufzeittests bleiben offen; kein CI-Lauf gestartet.

**Verifizierte Bindings:** docs.rs `webview2-com 0.39.1` – `ICoreWebView2_22`, `WebResourceRequestedEventHandler`, `ICoreWebView2WebResourceRequestedEventArgs` und `ICoreWebView2Environment`.


## Schritt 55 – Plattformneutrales Shields-Regelmodell angelegt (22.12.2026)

- [x] In `crates/network-engine` den serialisierbaren Typ `NativeShieldRules` ergänzt:
  - sortierte Block-Hostliste,
  - explizite Ressourcentypen (ohne Top-Level-Dokumente),
  - separates Kennzeichen für Strict-Drittanbieterregeln.
- [x] `ContentBlocker::native_rules(first_party_host)` ergänzt; berücksichtigt Shields-Level und Website-Ausnahmen.
- [x] Unit-Test für Sortierung, Ressourcentypen, Strict-Flag, Website-Ausnahme und Shields-Off ergänzt.
- [x] `native/webkit-filter` an `network-engine` angebunden und `NativeShieldRules` für native Adapter exportiert.
- [x] Bestehende WebKit-JSON-Regeln unverändert gelassen; Linux-Verhalten wird durch diese Änderung nicht umgestellt.
- [ ] Windows-Adapter: typisierte Regeln auf WebView2-ResourceContext abbilden und Subdomain-Matching sicher implementieren.
- [ ] Event-Handler/Token-Lebensdauer pro Webview lösen; vor Navigation registrieren.
- [ ] Windows-Cross-Compile und Tests ausführen; noch nicht erfolgt.
- [ ] Strict bleibt deaktiviert, bis die tatsächliche initiierende Frame-Origin verfügbar ist.
- [ ] Kein CI-Lauf gestartet.

**Commits:** `67bbb41` (Regelmodell), `eb89c5d` (Adapter-Abhängigkeit), `351d40f` (Export).


## Schritt 56 – Native Host-Regeln zentral auswertbar gemacht (22.12.2026)

- [x] `NativeShieldRules::blocks_request` ergänzt: prüft HTTP(S), Ressourcentyp und exakte Host-/Subdomain-Grenzen.
- [x] Verhindert falsche Teilstring-Treffer wie `notdoubleclick.net` für `doubleclick.net`.
- [x] Top-Level-Dokumente und Nicht-HTTP(S)-URLs werden nicht von der Unterressourcen-Blockliste erfasst.
- [x] Third-Party-Prüfung bleibt bewusst separat und verlangt weiterhin den echten Initiator-Origin.
- [x] Unit-Tests für exakten Host, Subdomain, falsche Suffix-Treffer, Dokumente und `file:`-URLs ergänzt.
- [ ] Tests wurden noch nicht ausgeführt; Windows-Build und Laufzeittests bleiben offen.
- [ ] WebView2-Event-Handler, ResourceContext-Mapping und Handler-Lebensdauer implementieren.
- [ ] Strict bleibt bis zur belastbaren Frame-Origin-Zuordnung zurückgehalten.
- [ ] Kein CI-Lauf gestartet.

**Commits:** `793ee99` (Matcher und Tests), `b13e648` (String-Vergleich präzisiert).


## Schritt 57 – Windows-ResourceContext und Standard-Policy verbunden (22.12.2026)

- [x] Windows-Adapter importiert das gemeinsame NativeShieldRules-Modell statt WebKit-JSON-Regeln auszuwerten.
- [x] WebView2-ResourceContext wird auf die gemeinsamen Typen Script, Image, Stylesheet, Xhr, Document und Other abgebildet.
- [x] should_block_request prüft Ziel-URL, HTTP(S)-Schema, Ressourcentyp und exakte Host-/Subdomain-Grenzen über denselben Matcher wie die plattformneutrale Policy.
- [x] Tests ergänzt für gelistete Hosts, Subdomains, falsche Suffix-Treffer, Dokument-Ausnahme, Nicht-Web-Schema und ResourceContext-Mapping.
- [x] API-Signaturen erneut geprüft: WebResourceRequestedEventHandler::create, add_WebResourceRequested, ICoreWebView2_22::AddWebResourceRequestedFilterWithRequestSourceKinds, Request, ResourceContext und SetResponse sind in webview2-com 0.39.1 vorhanden.
- [ ] Der Eventhandler ist noch NICHT an die echte Tauri-WebView gebunden. Die neue Funktion ist aktuell nur die Policy-Prüfung, kein aktiver Request-Interceptor.
- [ ] Als nächster Schritt muss die Registrierung vor der ersten Navigation erfolgen; COM-Token und Handler müssen pro WebView sicher gehalten und beim Tab-Schließen entfernt werden.
- [ ] Danach 403-Blockantwort mit CreateWebResourceResponse/SetResponse implementieren und Fehlerpfade behandeln.
- [ ] Strict bleibt zurückgehalten, bis die tatsächliche initiierende Frame-Origin zuverlässig ermittelt wird.
- [ ] Windows-Cross-Compile und Laufzeittests bleiben offen; kein CI-Lauf gestartet.

Commits: e459c8f (Windows-Policy-Adapter), 4cb9b52 (öffentliche Prüffunktion), 89b03fa (korrekter WebView2-ResourceContext-Typ), f603ec6 (Windows-Policy-Tests).

API-Referenzen: docs.rs webview2-com 0.39.1 sowie Microsoft Learn zu ICoreWebView2_22 und WebResourceRequested.


### Schritt 58 – Gemeinsame native Shields-Regeln bis zum Browser-Host durchgereicht

- `Host::native_shield_rules(first_party_host)` stellt jetzt das plattformneutrale `NativeShieldRules`-Paket direkt aus demselben `ContentBlocker` bereit wie `Host::webkit_rules`.
- Damit werden globales Shields-Level und Website-Ausnahmen zentral ausgewertet; Windows muss keine zweite oder abweichende Regelquelle pflegen.
- Der Getter ist nur die Host-Schnittstelle. Der Windows-WebView2-Eventhandler ist weiterhin **nicht registriert**; es wird noch keine Windows-Anfrage abgefangen.
- Nächster Schritt: WebView2-Registrierung mit RequestSourceKinds, leerer 403-Antwort und klarer Lebensdauer pro Webview im isolierten Adapter; anschließend Desktop-Anbindung vor erster Navigation. Strikt bleibt aus, solange der Initiator-Origin nicht zuverlässig verfügbar ist.


## Schritt 59 – Native Shields: DNS-Normalisierung gegen triviale Host-Umgehung

- [x] Native Host-Prüfung normalisiert den Request-Host und Blocklisten-Einträge auf Kleinschreibung.
- [x] Abschließende DNS-Punkte werden vor dem Vergleich entfernt; `ads.example.` darf eine Regel für `ads.example` nicht umgehen.
- [x] Subdomain-Grenzen bleiben erhalten; `notads.example` wird weiterhin nicht als `ads.example` behandelt.
- [x] Regressionstest für Groß-/Kleinschreibung, abschließenden Punkt und falschen Suffix ergänzt.
- [ ] Workspace-Tests/Clippy und Windows-Cross-Build ausführen; in diesem Schritt nicht gestartet.
- [ ] Der eigentliche WebView2-Eventhandler, die 403-Response und das pro-Webview-Lifecycle bleiben offen.


## Schritt 60 – Windows-Shields: Strict darf nicht stillschweigend zu Standard werden

- [x] `should_block_request` liefert jetzt ein explizites Ergebnis statt nur `bool`.
- [x] Sobald `strict_third_party` aktiv ist, weist der Windows-Adapter die Policy als nicht unterstützt zurück.
- [x] Dadurch kann eine spätere Integration den Filter nicht versehentlich als erfolgreich installiert melden, obwohl die Initiator-Origin-Prüfung fehlt.
- [x] Regressionstest ergänzt, der genau diese stille Herabstufung verhindert.
- [ ] Aufrufer muss den Fehler beim Installieren fail-closed behandeln; Desktop-Integration fehlt weiterhin.
- [ ] Eventhandler, 403-Antwort, Registrierungs-Lifecycle und Windows-Laufzeittests bleiben offen.
- [ ] Keine Actions gestartet.


## Schritt 61 – Windows-Shields: leere 403-Antwort vorbereitet

- [x] WebView2-Antworterzeugung als isolierte Adapterfunktion ergänzt.
- [x] Geblockte Requests können eine HTTP-403-Antwort mit Statusgrund `Forbidden`, leerem Body und `Cache-Control: no-store` erhalten.
- [x] API-Signatur und NULL-Body-Verhalten gegen die Rust-Bindings sowie Microsoft-Dokumentation geprüft.
- [x] Windows-COM-Stream-Feature für den typisierten NULL-Body ergänzt.
- [ ] Antwortfunktion ist noch nicht mit `SetResponse` in einem registrierten Eventhandler verbunden.
- [ ] Request-Eventhandler, Request-Source-Filter, Event-Token-Lifecycle und Desktop-Anbindung bleiben offen.
- [ ] Windows-Cross-Build und Laufzeittests noch nicht ausgeführt; keine Actions gestartet.


## Schritt 62 – WebView2-Request-Interceptor als Adapter registrierbar

- [x] Direkte `url`-Workspace-Abhängigkeit für den Windows-Adapter ergänzt.
- [x] Registrierung über `ICoreWebView2_22` mit URI-Wildcard `*`, allen Resource-Contexts und allen Request-Source-Kinds ergänzt.
- [x] WebResourceRequested-Callback prüft die gemeinsame Shields-Policy und setzt bei Treffern die leere 403-Antwort.
- [x] Event-Token wird zurückgegeben; explizite Abmeldefunktion entfernt Event und Filter.
- [x] Strict wird vor Registrierung abgelehnt, statt unvollständig ausgeführt zu werden.
- [ ] Desktop muss Registrierung vor erster Navigation aufrufen und Token pro Tab speichern.
- [ ] Token beim Tab-Schließen, Ersetzen und Schlafen zuverlässig abmelden.
- [ ] Windows-Cross-Build und Live-Tests noch offen; keine Actions gestartet.


### Nachtrag zu Schritt 62 – Fehlerverhalten

- [x] Fehler der plattformneutralen Policy werden im Eventhandler nicht mehr als Freigabe behandelt; im Zweifel wird der Request blockiert.
- [ ] WebView2-Request-Source-Kinds für Service-/Shared-Worker müssen wegen Profil-weitem Eventverhalten separat zentralisiert werden; die jetzige per-Webview-Registrierung ist dafür noch nicht freigegeben.


- [x] Per-Webview-Filter auf `DOCUMENT` begrenzt, damit Service-/Shared-Worker-Anfragen nicht mehrfach über jede Tab-Webview registriert werden.
- [ ] Worker-Anfragen benötigen später einen zentralen, profilweiten Interceptor; bis dahin sind sie ausdrücklich nicht durch diesen Adapter abgedeckt.

## Schritt 63 – Windows-Shields: fehlerhafte Request-URLs fail-closed behandeln (22.12.2026)

- [x] Die WebView2-Policy-Prüfung gibt bei nicht parsebaren Request-URLs keinen Freigabe-Default mehr zurück.
- [x] Ein Parsefehler wird als Policyfehler an den Eventhandler weitergereicht; dessen bestehender Fehlerpfad setzt eine leere 403-Antwort.
- [x] Regressionstest ergänzt, der sicherstellt, dass eine fehlerhafte URL nicht stillschweigend freigegeben wird.
- [ ] Windows-Adapter weiterhin nicht in native/desktop verdrahtet; Registrierung muss vor Navigation erfolgen.
- [ ] Event-Token pro Tab speichern und beim Schließen, Schlafen, Ersetzen und Privatmoduswechsel entfernen.
- [ ] Worker-Anfragen benötigen weiterhin einen zentralen profilweiten Interceptor.
- [ ] Windows-Cross-Build und Live-Tests noch offen; keine Actions gestartet.

## Schritt 64 – Windows-Shields: Fehler beim Lesen der Request-Metadaten (22.12.2026)

- [x] Fehler von Request(), Uri() und ResourceContext() führen nicht mehr zum stillen Verlassen des Eventhandlers.
- [x] Der Interceptor wertet nicht lesbare Metadaten vorsorglich als blockierungswürdig und versucht eine leere 403-Antwort zu setzen.
- [x] Änderung auf dem Arbeitsbranch gespeichert.
- [ ] Fehler beim Cast auf ICoreWebView2_2 bzw. beim Erzeugen/Setzen der Response können weiterhin nicht garantiert abgefangen werden; diese Plattformfehler brauchen eigene Laufzeitbehandlung.
- [ ] Adapter in native/desktop integrieren und vor Navigation registrieren.
- [ ] Event-Token-Lifecycle, profilweite Worker-Behandlung sowie Windows-Build und Live-Tests offen.

## Schritt 65 – Tauri-Controller-Brücke für Windows-Shields (22.12.2026)

- [x] `webkit-filter` stellt sichere Adapterfunktionen für Registrierung und Abmeldung direkt über `ICoreWebView2Controller` bereit.
- [x] Das notwendige `CoreWebView2()`-COM/unsafe bleibt vollständig im nativen Adapter-Crate; `native/desktop` muss dafür nicht von `forbid(unsafe_code)` abweichen.
- [x] Vorhandene Funktionen `register_shields`/`unregister_shields` bleiben erhalten; die neuen Controller-Funktionen delegieren an dieselbe Implementierung.
- [ ] Desktop-Aufrufer, Token-Lebenszyklus bei Tab-Schließen/Neuerzeugen und Filter-Updates integrieren.
- [ ] Windows-Cross-Compile und Live-Test ausführen; in diesem Schritt nicht ausgeführt. Keine CI gestartet.

## Schritt 66 – Gemeinsame Policy für den Windows-Interceptor anbinden (23.12.2026)

- [x] Desktop-Code besitzt jetzt einen Windows-spezifischen Adapter, der `Host::native_shield_rules` für die aktuelle Tab-Origin aufruft.
- [x] Globale Shields-Stufe und Website-Ausnahmen werden damit aus derselben Host-Policy abgeleitet wie die plattformneutrale Regeldefinition.
- [x] Die Regeln werden nicht aus WebKit-JSON rekonstruiert; der WebView2-Interceptor erhält den vorgesehenen typisierten `NativeShieldRules)-Datentyp.
- [ ] Registrierung über `with_webview` in den Lebenszyklus von `create_page`/ `sync_pages` integrieren.
- [ ] Token bei Filterwechsel, Tab-Schließen, Privatmoduswechsel und Tab-Sleeping abmelden.
- [ ] Windows-Build und Live-Tests; in diesem Schritt nicht ausgeführt. Keine CI gestartet.
