# Arbeitsanweisung für die nächste KI / den nächsten Entwickler

Projekt: **Andromeda Browser** (Repo `ricodessau-create/gaming-browser`, Stand 20.12.: alle Arbeitsbranches sind in `main` gemergt, nur PR #1 ist offen und stammt nicht aus dieser Arbeit – Rico entscheidet). Standing-Anweisung von Rico: Änderungen nach jedem Schritt prüfen (fmt, clippy, Tests, tsc, lint, build, CI) und dann sofort per PR nach `main` mergen.
Nutzer: Deutsch. **Oberste Priorität: Sicherheit und Datenschutz** vor neuen Features.
Bei laufenden Projekten am Ende jeder Antwort die Bereiche **Erledigt** und **Noch zu tun** aufführen.

## Aktueller Stand (1.1.2027)

`main` enthält alles bis Schritt 55 (PR #43). Der mit Rico vereinbarte Umfang für Version 1.0 ist gebaut; offen ist sein Windows-Test (er testet erst, wenn alles fertig ist). CI (Ubuntu, Windows; macOS nur manuell) ist grün, inklusive Test der echten App (`scripts/smoke.py`, Testkanal `testkit.rs`). Details je Funktion stehen in den Abschnitten „Schritt 34“ bis „Schritt 55“ unten – dort nachsehen, bevor etwas neu gebaut wird.

## Noch zu erledigen – Priorität

### Datenschutz und Inhaltskontrolle
- [ ] Berechtigungsabfrage: Schritt 56 ist gebaut (Anfrage wird abgelehnt, Leiste „Erlauben und neu laden / Nie erlauben“ setzt die Website-Ausnahme). Offen: live prüfen (echte Seite mit Kamera/Standort), „Nur dieses Mal/Sitzung“ statt dauerhaft, Liste erteilter Rechte je Website zum Widerrufen in der Seitenleiste.
- [ ] Nativer Tracker-/Werbefilter auf **macOS** (WKContentRuleList) fehlt; macOS insgesamt kaum geprüft.
- [ ] EasyList/EasyPrivacy (bisher nur StevenBlack-Hosts-Liste plus feste kosmetische Selektoren).
- [ ] Fingerprinting-Schutz messbar umsetzen.
- [ ] YouTube-Filter gegen echtes YouTube prüfen (bisher nur nachgebaute Seite); keine 100-Prozent-Garantie behaupten.
- [ ] Gespeicherte Berechtigungsentscheidungen außerhalb des Tauri-Handlers separat testen (Windows: WebView2-Speicher zurücksetzen).

### Funktionen
- [ ] Erweiterungen, Lizenzprüfung. Sync: Schritt 59 deckt nur Lesezeichen ab; Verlauf/Einstellungen/Passwörter bewusst nicht; kein Abgleich zwischen Geräten im Hintergrund.
- [ ] Auto-Updater (braucht einen Signierschlüssel – Rico entscheidet) und Download über die Homepage; Installer sind unsigniert.
- [ ] macOS-Lücken (Downloads-Fortschritt, Stumm/Schlaf, Tastenkürzel, Speichermessung).

### Noch nicht geprüft
- Tastenkürzel, hörbares Stummschalten, Dateidialog, Dateimanager, Twitch/Discord/WhatsApp und YouTube mit echter Anmeldung, Aussehen unter Windows, Fensterknöpfe (Minimieren/Maximieren/Ziehen) auf einem echten Desktop, Resize, HTTP→HTTPS-Abbruchpfad, echte Kamera/Mikro-Hardware, Windows-Test durch Rico.

### Offene Git-Punkte (Rico entscheidet)
- **PR #1** (`feature/andromeda-gaming-browser-foundation`, 114 Commits): die alte Grundlage von vor der Reparatur; nicht Teil dieser Arbeit, überschneidet sich stark mit `main`.
- **`work/andromeda-tab-sleep-ui`** (100 Commits, 20.–23.12., nicht in `main`): parallele Umsetzung von Datenschutz-Durchsetzung, Windows-Filter und Berechtigungen. Lässt sich **nicht sauber mergen** (Konflikte in 12 Dateien, u. a. `native/desktop/src/lib.rs`, `webkit-filter/src/windows.rs` als Add/Add). `main` hat dieselben Funktionen unter echtem Windows in der CI bestätigt. Vermutlich nur als Fundgrube: einzig eigenständig wirkt der WebView2-Adapter zum Zurücksetzen gespeicherter Berechtigungen. Nicht ungeprüft mergen.
- Alte, bereits in `main` enthaltene Branches (`claude/*`, `work/andromeda-ci-hardening`) können auf GitHub gelöscht werden (aus der Sandbox nicht möglich: Löschen wird vom Proxy blockiert).

**YouTube-Hinweis:** Werbe- und Videoinfrastruktur kann sich überschneiden. Das Blockieren gemeinsamer Google-/YouTube-Hosts kann die Wiedergabe beschädigen. Nur gezielte Regeln verwenden und laufend regressionsprüfen.

## Schritt 56 – Berechtigungsabfrage (1.1.2027)
- `native/desktop/src/lib.rs`: `permission_decision` → `Allow` (Schalter an und Website ausdrücklich erlaubt), `Deny` (Schalter aus oder Website ausdrücklich verboten) oder `Ask(schlüssel)` (Schalter an, keine Entscheidung). Die Engine bekommt bei `Ask` immer `Deny`; zusätzlich geht das Event `permission-request` `{origin, key}` an die Oberfläche (nur http/https). Vorher entschied bei `Ask` die Engine selbst (unter Windows mit WebView2-eigener Abfrage).
- `App.tsx`: Leiste `.permission-bar`; „Erlauben und neu laden“ setzt per `setSitePrivacyOverrides` die Ausnahme `true` und lädt den Tab neu, „Nie erlauben“ setzt `false`. Schlüssel/Texte: `PERMISSION_LABELS`.
- Test: `permission_is_never_granted_without_explicit_site_choice`. Geprüft: fmt, clippy, Tests, tsc, lint, build. Nicht live geprüft.

## Schritt 57 – Fail-closed „Strikt“ live bestätigt (1.1.2027)
Echte App im Testmodus (Xvfb, `XDG_DATA_HOME` auf Temp-Ordner, `shield-filters` als **Datei** statt Ordner, Stufe Strikt, Seite von lokalem Server): Der Server bekam **keine einzige Anfrage**, der Tab blieb leer („Neuer Tab“). Kontrolllauf mit intaktem Filter lud die Seite normal. Log bei Fehler jetzt „Seite bleibt leer“ statt fälschlich „ungefiltert“. Unter Standard lädt die Seite bei Filterfehler weiter (bewusst, Log „ungefiltert“). Nicht geprüft: die Fehlermeldung, die der Nutzer in der Oberfläche sieht.

## Schritt 58 – Verschachtelte Lesezeichen-Ordner (1.1.2027)
- `crates/library/src/lib.rs`: Ordner bleiben ein String, verschachtelt als Pfad `A / B` (`FOLDER_SEP`, höchstens `MAX_FOLDER_DEPTH` = 4 Ebenen). `import_html` hängt Unterordner an den Eltern-Pfad (tiefere Ebenen landen im letzten erlaubten Ordner; „/“ im Namen wird zu „-“). `export_html` schreibt daraus wieder echte verschachtelte `<DL>`-Ebenen (`export_level`). `set_bookmark_folder` nimmt Eingaben wie `Arbeit/Projekte` (`clean_folder_path`).
- UI: Eingabefeld erlaubt 200 Zeichen, Platzhalter erklärt die Schreibweise; Gruppen zeigen den vollen Pfad als Überschrift (kein Baum, keine eingeklappten Ebenen).
- Tests: `nested_folders_survive_export_and_import`, angepasste Import-/Ordner-Tests. Nicht live in der Oberfläche geprüft.

## Schritt 59 – Verschlüsselte Sync-Datei (1.1.2027)
- `crates/secure-store`: `seal_with_passphrase` / `open_with_passphrase` (Format `ANDP1` + 16 Byte Salz + `ANDV1`-Block; Schlüssel per Argon2id aus der Passphrase, Mindestlänge 8 Zeichen, nie gespeichert), `armor`/`unarmor` (Base64-Text). Öffnen ohne Kennung schlägt immer fehl (kein Klartext-Durchreichen).
- Befehle `exportSync{passphrase}` (Desktop schreibt `andromeda-sync.andsync` in den Download-Ordner, Modus 0600, zeigt sie im Dateimanager) und `importSync{data,passphrase}` (Host entschlüsselt, nutzt denselben sicheren HTML-Import wie `importBookmarks`; vorhandene Lesezeichen bleiben, nichts wird überschrieben). Inhalt: nur Lesezeichen inkl. Ordnerpfade.
- UI: Bereich „Sync-Datei (verschlüsselt)“ im Lesezeichen-Panel (Passphrase-Feld, Speichern, Laden).
- Live in der echten App bestätigt (Testkanal): Export mit zu kurzer Phrase abgelehnt, Datei enthält keinen Klartext, Modus 0600, Reimport mit richtiger Phrase, falsche Phrase → Fehlermeldung. Nicht geprüft: Aussehen des Bereichs in der Oberfläche, Dateidialog, Windows/macOS.

## Schritt 34 – Datenschutz-Schalter wirken (26.12.2026)

- [x] Werbung/Tracker/Cookies/Bilder als Content-Blocker-Regeln (`ContentBlocker::page_rules`, Linux); JavaScript, Pop-ups, Autoplay, Medienzugriff, Cookie-Policy als WebKit-Einstellungen (`apply_engine_settings`); Seitenskript `network-engine/src/page_guard.js` (alle Plattformen) für Pop-ups, Autoplay, Zwischenablage, WebRTC, Fingerprinting (nur Grundschutz, umgehbar).
- [x] Berechtigungen folgen der Policy: erlaubt wird nur bei ausdrücklicher Website-Ausnahme.
- [x] Geänderte Policy baut betroffene Webviews neu. UI: Website-Ausnahmen; nicht durchgesetzte Schalter sind gesperrt (`StateDto.unavailablePrivacy`).
- [x] Sicherheitsfehler behoben: iframe-Navigationen überschrieben die Adresse des Tabs. Die Adressleiste folgt jetzt nur der Hauptseite (`page_committed`, geordnete Warteschlange `later`).
- [x] Live unter Linux (Xvfb) geprüft: Standardschalter, JavaScript aus, Bilder aus, iframe mit Tracking-Parameter, Link mit `utm_*`, Website-Ausnahme speichern. Kamera/Mikrofon mit echter Hardware und Cookie-Blockade mit echter Drittseite nicht geprüft.
- Grenze: Ein Rahmen, dessen Adresse bereinigt werden müsste, bleibt leer (auch verschachtelte/umgeleitete Rahmen prüfen). Seiten ohne pushState-Meldung (Single-Page-Apps) ändern die Adressleiste nicht.

## Schritt 35 – Windows-Filter, Echttest in CI, Installer (26.12.2026)

- [x] WebView2-Filter (`native/webkit-filter/src/windows.rs`, `ContentBlocker::blocks_subresource`): Werbung, Tracker, Bilder, Strikt = Drittanbieter-Skripte. Drittanbieter-Cookies unter Windows weiter ohne Wirkung.
- [x] `gaming-browser/scripts/smoke.py` startet die echte App (Debug: `ANDROMEDA_START_URL`) und prüft am Server, dass ein Tracker nicht ankommt und das Seitenskript wirkt. Läuft in CI unter Ubuntu und Windows.
- [x] `.github/workflows/installer.yml` baut Installer (Windows NSIS, Linux deb/AppImage, macOS dmg) als Actions-Artefakte. Unsigniert: Windows/macOS warnen beim Start. Kein Auto-Update.
- [ ] macOS: nativer Netzfilter (WKContentRuleList) fehlt weiter.

**Actions (29.12.2026):** Das Repo ist jetzt öffentlich, Builds kosten nichts mehr. `Andromeda CI` ist an; `Andromeda Installer` ist auf Ricos Wunsch pausiert (vor dem Bauen erst einschalten). Mac-Runner sind oft überlastet und brechen nach langer Wartezeit ab. **Nie Schlüssel oder Zugangsdaten einchecken.**

**Actions-Minuten sparen (26.12.2026):** Installer nur manuell, macOS-CI nur manuell, keine Doppelläufe mehr. Vor Releases die CI einmal manuell starten.

## Schritt 36 – Große Sperrliste (26.12.2026)

- [x] StevenBlack/hosts (MIT, `crates/network-engine/lists/`, ~49.000 Domains) zählt zum Werbeblocker; Regeln werden zwischengespeichert, übersetzte WebKit-Filter von der Platte geladen. Erster Start mit neuer Regelkombination ~3–5 s langsamer (Debug, Linux), danach sofort.
- [x] Lokal unter Linux geprüft (Tests, Smoke-Test). Windows ungeprüft, da Actions-Kontingent bis 01.01.2027 leer.
- [ ] Liste automatisch aktualisieren; EasyList/EasyPrivacy, kosmetische Filter.

## Schritt 37 – RAM-Limiter und Ressourcenmonitor (26.12.2026)

- [x] `Command::SetRamLimit` (Datei `ramlimit` neben der Sitzung), Speicher per `sysinfo`/PSS (`native/desktop/src/memory.rs`), über dem Limit schläft je 5 s der am längsten ungenutzte erlaubte Tab. Debug: `ANDROMEDA_RAM_MB`.
- [x] Ressourcenmonitor-Panel; CPU-Anzeige im Game Mode entfernt (wurde nie durchgesetzt).
- [x] Unter Linux live geprüft (3 von 4 Tabs eingeschlafen). Windows ungeprüft; macOS misst nicht (`memoryMb = null`).

## Schritt 38 – Tastenkürzel, Zoom, Suche auf der Seite (26.12.2026)

- Kürzel werden nativ an jeder Webview abgefangen (`native/desktop/src/shortcuts.rs`; Linux GTK `key-press-event`, Windows `AcceleratorKeyPressed` in `webkit-filter`), Seiten bekommen kein IPC.
- Strg+T/W/Umschalt+T/Tab/L/F/H/D/R, F5, Alt+Links/Rechts, Strg +/-/0.
- `Command::FindInPage` (führt die Desktop-App per `window.find` aus), Suchleiste in `App.tsx`.
- macOS: nur Strg/Cmd+T/W/L bei Fokus in der Oberfläche.
- Live geprüft (Linux): Zoom, Suche, neuer Tab, schließen, wiederherstellen. Windows nur übersetzt, nicht ausgeführt.
- Windows-Code lässt sich ohne Actions prüfen: Rust-Quellen passend zu `rustc -V` klonen (mit Submodul `library/backtrace`), `apt install mingw-w64`, dann `__CARGO_TESTS_ONLY_SRC_ROOT=<quellen>/library RUSTC_BOOTSTRAP=1 cargo check -Zbuild-std=std,panic_abort --target x86_64-pc-windows-gnu -p andromeda-desktop` (eigenes `CARGO_TARGET_DIR`).

## Schritt 39 – Werbeflächen und Cookie-Banner ausblenden (26.12.2026)

- `crates/network-engine/src/cosmetic.js`: feste Selektorliste, per `adoptedStyleSheets` (wirkt trotz strenger CSP), an den Schalter „Werbeblocker“ gebunden. Nur ausblenden, nie zustimmen.
- Live geprüft (Linux) mit Testseite; nicht gegen echte Seiten geprüft.
- Achtung beim Prüfen: Exit-Codes nie hinter `| tail` verstecken; vor dem Smoke-Test keinen Server auf Port 8099 laufen lassen.

## Schritt 40 – Links im Hintergrund-Tab (26.12.2026)

- Linux: Mittelklick und Strg+Klick (`install_link_clicks`), live geprüft. Windows macht das WebView2 selbst (nicht geprüft).
- Geprüft: offene Tabs werden nach einem Neustart wiederhergestellt.

## Schritt 41 – Downloads: Fortschritt und Abbrechen (26.12.2026)

- `native/desktop/src/transfers.rs` (Linux: WebKit `download-started`; Windows: `install_downloads` in `webkit-filter`), `Command::CancelDownload`, Status `cancelled`, `receivedBytes`/`totalBytes`.
- Live geprüft (Linux): Fortschrittsbalken, Abbrechen, keine Teildatei übrig. Windows nur übersetzt, nicht ausgeführt. macOS: nicht vorhanden.
- Offen: zwei gleichzeitige Downloads derselben Adresse werden nur der Reihe nach zugeordnet.

## Schritt 42 – Sperrliste aktualisiert sich selbst (26.12.2026)

- `native/desktop/src/updates.rs` lädt wöchentlich die StevenBlack-Liste (HTTPS, nur bei aktivem Werbeblocker), `Host::update_blocklist` prüft (10.000–150.000 Domains, nur schlichte Namen) und speichert `blocklist.txt`; ohne Netz gilt die alte/eingebaute Liste.
- Von Unterdomains abgedeckte Einträge werden entfernt, sonst startet Linux rund 1,5 s langsamer.
- Live geprüft (Linux): echter Download. Windows nur übersetzt.

## Schritt 43 – Windows-Testbuild ohne Actions (26.12.2026)

- Zusätzlich zur Prüfung aus Schritt 38: `npm run build`, dann `cargo build --release -Zbuild-std=std,panic_abort --target x86_64-pc-windows-gnu -p andromeda-desktop --features tauri/custom-protocol` (gleiche Umgebungsvariablen). `andromeda.exe` + `WebView2Loader.dll` als ZIP an Rico gegeben.
- Diese Fassung wurde nie unter Windows gestartet. Warten auf Ricos Testergebnis.

## Schritt 44 – Letzte graue Schalter (26.12.2026)

- „Automatische Downloads“: aus = zweiter Download desselben Tabs innerhalb 5 s wird als `blocked` abgewiesen (`download_burst`). Live geprüft (Linux).
- „YouTube-Filter“: `youtube.js` (Werbung im Player überspringen, Kacheln ausblenden). Nur gegen eine nachgebaute Seite geprüft, nicht gegen echtes YouTube.

## Schritt 45 – Fehlerkorrekturen vor dem Windows-Test (26.12.2026)

- Regel: Auf dem Haupt-Thread (Webview-Rückrufe) nie `pages` oder `serial` sperren – beide werden über blockierende Webview-Aufrufe gehalten. Der Download-Schutz hat deshalb eine eigene Sperre.
- `transfers::cancel` ruft den Abbruch erst nach Freigabe der `thread_local`-Liste auf (WebView2 kann sofort zurückrufen).

## Schritt 45b – weitere Fehlerkorrekturen vor dem Windows-Test (26.12.2026)

- Regel: Auf dem Haupt-Thread (Webview-Rückrufe) nie `pages` oder `serial` sperren – beide werden über blockierende Webview-Aufrufe gehalten. Der Download-Schutz hat deshalb eine eigene Sperre.
- `transfers::cancel` ruft den Abbruch erst nach Freigabe der `thread_local`-Liste auf (WebView2 kann sofort zurückrufen).

## Schritt 46 – Passwortmanager (26.12.2026)

- `crates/passwords` (verschlüsselte `passwords.bin`, strenge Herkunft, nie Klartext, unlesbare Datei wird nie überschrieben), IPC `get/save/remove/reveal/generate/fillPassword`, `passwords.tsx`, `native/desktop/src/fill.js`.
- Kein automatisches Ausfüllen, kein Mitlesen aus Seiten; Ausfüllen nur per Klick bei exakt gleicher Herkunft. Kein Master-Passwort.
- Live geprüft (Linux, Dateischlüssel): speichern, ausfüllen, kein Klartext. Windows-Schlüsselbund und -Ausfüllen nicht ausgeführt.

## Schritt 47 – Stummschalten und Tab-Schlaf unter Windows (26.12.2026)

- Fehler: Unter Windows tat „Stumm“ nichts, und `page_plays_audio` meldete immer `true` – dadurch schlief nie ein Tab und der RAM-Limiter war wirkungslos.
- `webkit_filter::{set_muted, is_playing_audio}` (`ICoreWebView2_8`); im Zweifel gilt ein Tab weiter als laut.
- Nur für Windows übersetzt und per Clippy geprüft, **nicht unter Windows ausgeführt**. macOS: weiterhin ohne Stumm/Schlaf.

## Schritt 48 – Drittanbieter-Cookies unter Windows (26.12.2026)

- `webkit_filter::block_third_party_cookies`: DevTools-Protokoll `Network.enable` + `Network.setCookieControls`, vor dem ersten Laden jeder Webview; gilt je nach Website-Einstellung, ohne Neustart.
- Befehl lokal mit Chromium 159 geprüft (gesperrt als Drittanbieter, direkter Besuch behält Cookie). **In WebView2 unter Windows nie ausgeführt.** Das Protokoll ist als experimentell gekennzeichnet und kann sich ändern.
- Die Startparameter `--test-third-party-cookie-phaseout` u. ä. wirkten im Test nicht – nicht verwenden.
- Offen: Lehnt WebView2 den Befehl ab, steht das nur auf stderr (im Strikt-Modus bleibt die Seite leer); die Oberfläche zeigt es nicht an.

## Schritt 49 – Anzeige: blockiert auf dieser Seite (27.12.2026)

- Unter Windows zählt der Anfragefilter je Webview (`AppState::blocked`), Anzeige in Shields und an der Adressleiste (`StateDto.page_blocked`), Aktualisierung spätestens nach einigen Sekunden.
- Nicht gezählt: ausgeblendete Werbeflächen; Linux/macOS (WebKit meldet Sperren nicht) zeigen wie bisher die alte Gesamtzahl.
- **Nie unter Windows ausgeführt.**

## Schritt 50 – Privatmodus hinterlässt nichts mehr (27.12.2026)

- Fehler: Nach dem Ausschalten blieben private Tabs samt Zurück-Verlauf und private Website-Ausnahmen erhalten und wurden gespeichert.
- Jetzt stellt der Host beim Verlassen den Stand davor wieder her; private Tabs sind dann zu. Regressionstest `leaving_private_mode_discards_private_tabs_and_policy_changes`.
- Bewusst behalten: im Privatmodus gesetzte Lesezeichen.

## Schritt 51 – CPU- und Netzwerk-Limiter (28.12.2026)

Beginn des Gaming-Pakets (Reihenfolge: Limiter, Hot-Tabs-Killer, Seitenleiste Twitch/Discord/WhatsApp, Aufräumen/Themes/Sounds; danach Auto-Updater, Sync per Datei, Erweiterungen, macOS-Lücken, CI).

- [x] Ressourcen-Panel: CPU-Limit (75/50/35/25 %) und Netzwerk-Limit (50/20/10/5/2 Mbit/s je Seite), gespeichert neben `ramlimit` (nicht im Privatmodus).
- [x] Windows: je Webview per DevTools `Emulation.setCPUThrottlingRate` und `Network.emulateNetworkConditions`. Außerhalb von Windows sind die Regler gesperrt.
- [x] Beide Befehle gegen Chrome getestet (CPU und Download messbar gebremst, bleibt nach Seitenwechsel, Aufheben wirkt). Tests, Clippy, tsc, Lint, Build und Windows-Compile-Check grün.
- [ ] Nicht unter echtem Windows/WebView2 geprüft. Vermutlich nicht erfasst: Frames fremder Herkunft, Worker, GPU, Videodekodierung, Datei-Downloads.

## Schritt 52 – Hot-Tabs-Killer (28.12.2026)

- [x] Ressourcen-Panel listet alle Tabs, hungrigste zuerst, je mit Schließen-Knopf.
- [x] Windows: alle 5 s `Performance.getMetrics` je Webview (Rechenzeit in Prozent, JavaScript-Speicher); Auswertung in `native/desktop/src/usage.rs` mit Test.
- [ ] Nicht unter echtem Windows geprüft. Linux/macOS: nur Liste ohne Messwerte. Grafik- und Videospeicher sind nicht erfasst.

## Schritt 53 – Seitenleiste Twitch, Discord, WhatsApp (28.12.2026)

- [x] Eigene native Webview links neben dem Tab (`side-*`), gleicher Schutz wie Tabs, keine IPC; läuft versteckt weiter, wenn geschlossen.
- [x] Unter Linux in Xvfb geprüft: Öffnen und Schließen, Smoke-Test grün. Die Dienste selbst sind nicht geprüft (kein Zugriff aus der Umgebung), Windows nur Compile-Check.

## Schritt 54 – Aufräumen, Farbthemen, Klick-Sounds (28.12.2026). Gaming-Paket damit vollständig gebaut

- [x] Einstellungen: Zwischenspeicher leeren (`ClearCache`, Anmeldungen bleiben; Linux und Windows, macOS wirkungslos) und Verlauf älter als 30 Tage löschen (`PruneHistory`).
- [x] Vier Farbthemen (Farbdrehung der Oberfläche, `apps/desktop/src/lib/look.ts`; auch Statusfarben drehen mit) und erzeugte Klick-Sounds, standardmäßig aus.
- [x] In Xvfb geprüft: Panel, Themenwechsel, Smoke-Test. Ton und Windows-Verhalten nicht geprüft.
- [ ] macOS: Knopf „Zwischenspeicher leeren“ ausblenden oder umsetzen (mit den macOS-Lücken).

## Schritt 55 – Echte App in der CI geprüft, Filterlücken geschlossen (29.12.2026)

- [x] Testkanal `native/desktop/src/testkit.rs`: nur in Debug-Builds und nur mit `ANDROMEDA_TESTKIT=1`; ein JSON-Befehl je Zeile auf stdin. `scripts/smoke.py` steuert damit die echte App und prüft am lokalen Server, was ankommt. **Neue Funktionen dort mit einer Prüfung ergänzen.**
- [x] Unter echtem Windows/WebView2 bestätigt (CI 52576203368): Tracker- und Bildersperre, Zähler je Seite, Drittanbieter-Cookies, CPU- und Netzwerk-Limit, Verbrauch je Tab, Speichermessung, Stumm-Befehl, Passwort-Tresor mit Schlüsselbund und Ausfüllen, Seitensuche, JavaScript-Schalter, Privatmodus, Zwischenspeicher, Downloads mit Fortschritt/Abbruch/Salvenschutz, Sitzung nach Neustart, Tab-Schlaf. Damit sind die Vermerke „nie unter Windows ausgeführt“ in den Schritten 36–54 dafür überholt.
- [x] Lücke Windows: Der Filter ließ Anfragen ungeprüft durch, wenn der Host gerade gesperrt war. Er nutzt jetzt einen eigenen Regelstand (`RequestFilter`, `AppState::filter`).
- [x] Lücke Linux, auch Windows abgesichert: Eine neue Webview konnte navigieren, bevor ihr Filter stand. Erste Adresse jetzt über `first_loads`; Webviews nur noch mit `navigate_page` navigieren.
- [x] Shields-Stufe, Websites ohne Shields und Suchmaschine gingen beim Neustart verloren; jetzt verschlüsselt in `settings.json`.
- [x] Titel höchstens einmal je Sekunde (`titles.rs`), Sitzung nur bei Änderung schreiben.
- [ ] Nicht geprüft: Tastenkürzel, Ton (hörbar stumm), Dateidialog, Dateimanager, Twitch/Discord/WhatsApp und YouTube mit echter Anmeldung, Aussehen unter Windows, macOS insgesamt.

Nächstes: (1) Auto-Updater (braucht einen Signierschlüssel; Rico entscheidet) und Download über die Homepage, (2) Sync als verschlüsselte Export-/Importdatei, (3) Erweiterungen prüfen, (4) macOS-Lücken.

## Version 1.0 (Umfang)

Mit Schritt 46 ist der mit Rico vereinbarte Umfang gebaut; offen ist sein Windows-Test. Nicht Teil von 1.0: Synchronisation, automatische Updates, Erweiterungen, macOS-Lücken.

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
## Noch nicht verifiziert
Siehe Abschnitt „Noch nicht geprüft“ ganz oben (dort gepflegt). Am 17.12. live bestätigt (Linux/Xvfb): Tab-Wechsel/Schließen, neuer Tab, Sitzungswiederherstellung, Lesezeichen-Ordner, HTML-Export/-Import.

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
Arbeitsbranch `claude/...`, dann PR und direkt nach `main` mergen (Vorgabe von Rico). Commit-Nachricht endet mit:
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
- [ ] CI für die beiden Policy-Commits abwarten und eventuelle Format-/Clippy-/Testfehler korrigieren.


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
- [ ] Oberfläche muss die Commands nutzen; native Durchsetzung bleibt separat erforderlich.
- [ ] CI für diesen Schritt abwarten.


## Schritt 33 – Privacy-Einstellungen in der Oberfläche (18.12.2026)

- [x] Einstellungen laden die gespeicherte Privacy-Policy über `getPrivacyPolicy`.
- [x] Alle 17 Felder sind einzeln schaltbar und werden über `setGlobalPrivacySettings` gespeichert.
- [x] Speichern-/Fehlerzustände werden in der Oberfläche angezeigt.
- [x] Im Privatmodus sind dauerhafte Änderungen an den globalen Einstellungen deaktiviert.
- [x] Die Oberfläche kennzeichnet ausdrücklich, dass die Schalter derzeit nur Vorgaben speichern und noch keine native Schutzwirkung haben.
- [ ] Website-spezifische Ausnahmen mit eigener UI ergänzen.
- [ ] Native Durchsetzung der Einstellungen auf Windows, macOS und Linux implementieren, bevor die Schalter als wirksame Schutzfunktionen gelten.
- [ ] CI für die UI- und CSS-Änderungen abwarten.

- 19.12. (Schritt 18, Review durch Claude): Der parallel entstandene Branch `work/andromeda-tab-sleep-ui` (≈45 Commits vom 17./18.12.: Anzeige schlafender/angehefteter/stummer Tabs, Game-/angeheftete Tabs schlafen nie, Berechtigungssperre per Tauri `on_permission_request` auf allen Plattformen, Privacy-Policy-Modell + verschlüsselte Speicherung + Einstellungs-UI, Strikt-fail-closed-Tests) wurde geprüft und gemergt: fmt/clippy/alle Rust-Tests/tsc/lint/build grün, CI grün, Live-Smoke-Test in Xvfb (Tab schläft ein, Mond-Symbol in der Tab-Leiste). Nicht erneut live geprüft: Berechtigungssperre mit dem neuen Tauri-Handler, Privacy-Einstellungs-UI.
