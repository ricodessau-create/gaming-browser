# Andromeda Browser

> **Offene Aufgaben und aktueller Entwicklungsstand:** [ARBEITSANWEISUNG.md](ARBEITSANWEISUNG.md)

**Surfe. Spiele. Gewinne.** – ein Gaming-Browser mit Rust-Kern, React-Oberfläche und nativen Desktop-Webviews.

Der Quellcode liegt in `gaming-browser/`. Das Projekt befindet sich in aktiver Entwicklung und ist noch keine fertige Browser-Veröffentlichung.

## Entwicklungsstart

```bash
cd gaming-browser
npm ci
npm run dev
```

Der Vite-Entwicklungsserver baut und startet den Rust-Host automatisch. Für die Desktop-App:

```bash
npm run build
cargo run -p andromeda-desktop
```

Unter Linux werden die WebKitGTK-/GTK-Entwicklungspakete benötigt. Die UI-Webview ist die einzige Webview mit Zugriff auf Browser-IPC; normale Webseiten-Webviews erhalten keine Host-Befehle.

**Sicherheit:** `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` niemals im normalen Betrieb setzen. Diese und ähnliche Variablen sind ausschließlich für isolierte GUI-Tests gedacht.

## Architektur

| Bereich | Aufgabe | Stand |
| --- | --- | --- |
| `browser-core` | Tabs, Navigation, Verlauf, Anheften und Stummschalten als Browserzustand | Implementiert |
| `network-engine` | URL-/Suchauflösung, Tracking-Parameter entfernen, HTTPS-Upgrade, Shields-Regelgenerierung und Privacy-Policy | Kernlogik vorhanden; erste Linux-WebKit-Schalter aktiv; übrige Durchsetzung offen |
| `resource-manager` | Tab-Sleeping-Planung und RAM-Budget | Planung vorhanden; plattformübergreifende Live-Durchsetzung offen |
| `game-engine` | Game-Mode-Profile und Erkennung von Spieleseiten | Policy/Erkennung vorhanden; echte CPU-/RAM-/Netzwerk-Limits offen |
| `library` | Verlauf, Lesezeichen, Ordner und HTML-Import/-Export | Implementiert |
| `downloads` | Download-Sicherheitsprüfung, Dateinamenbereinigung und Kollisionsschutz | Kernlogik implementiert |
| `secure-store` | ChaCha20-Poly1305, atomare private Dateien und OS-Schlüsselbund mit Datei-Fallback | Implementiert; Plattformtests weiter erforderlich |
| `session-manager` | Sitzung sichern und wiederherstellen | Implementiert |
| `licensing` | Editionen und Feature-Freigaben | Grundmodell; echte Lizenzprüfung offen |
| `ipc-contract` | Typisierter JSON-Vertrag zwischen UI und Host | Implementiert |
| `native/browser-host` | Verbindet Rust-Crates und verarbeitet typisierte Befehle | Implementiert |
| `native/desktop` | Tauri 2, Fenster und getrennte native Webviews pro Tab | Grundfunktion implementiert |
| `native/webkit-filter` | Native WebKit-Content-Filterintegration | Linux-Adapter vorhanden |

## Bereits umgesetzt

- React-/TypeScript-Oberfläche mit nativer Tauri-Desktop-Hülle.
- Tabs, Navigation, Zurück/Vorwärts, Adressleisten-Suche und Vorschläge.
- Verlauf und Lesezeichen mit Ordnern sowie HTML-Import/-Export.
- Download-Verarbeitung mit Dateinamenbereinigung, Gefahrenhinweisen und Kollisionsschutz.
- Verschlüsselte Sitzung, Bibliothek und Privacy-Policy; OS-Schlüsselbund wird bevorzugt, geschützte Schlüsseldatei dient als Fallback.
- Privatmodus mit getrennten Webview-Daten und ohne dauerhafte Policy-Speicherung.
- Tab-Sleeping-Grundlogik, Ausnahmen für aktive/angeheftete/audiowiedergabende Tabs und Spieleseiten.
- Shields-Regelgenerierung; native Unterressourcenfilterung ist derzeit nur unter Linux vorhanden.
- Globale Privacy-Einstellungen und Origin-basierte Website-Ausnahmen für 17 Policy-Felder können gespeichert und in der UI verwaltet werden. Unter Linux setzen WebKit-Webviews bereits JavaScript-, Bild-, Zwischenablage- und automatische Popup-Einstellungen nativ um; weitere Felder und Windows/macOS-Adapter sind offen.
- CI für Frontend und Rust auf Ubuntu, Windows und macOS.

## Wesentliche offene Arbeiten

1. **Native Datenschutz-Durchsetzung:** Unter Linux werden JavaScript, automatisches Laden von Bildern, JavaScript-Zwischenablagezugriff und automatische JavaScript-Pop-ups bereits nativ anhand der effektiven Policy gesteuert. Cookies, Drittanbieter-Cookies, Medien, WebRTC, Geräteberechtigungen und Downloads sowie die entsprechenden Windows-/macOS-Adapter sind noch offen.
2. **Werbe- und Trackerfilter:** Windows-WebView2- und macOS-WKWebView-Adapter fehlen. EasyList/EasyPrivacy, Aktualisierung, kosmetische Filter und echte Trefferzähler sind offen.
3. **YouTube:** Gezielte Werbefilter und Regressionstests für Startwerbung, Mid-Roll, Shorts, Suche, Anmeldung und normale Wiedergabe fehlen. Keine pauschale Sperre von Video-Infrastruktur und keine 100-Prozent-Garantie.
4. **Gaming-Funktionen:** Echte CPU-/RAM-/Netzwerkbegrenzung und FPS-Overlay fehlen. Tab-Sleeping und Stummschaltung müssen auf Windows/macOS separat verifiziert bzw. ergänzt werden.
5. **Weitere Browserfunktionen:** Erweiterungen, Synchronisierung, Passwortmanager, vollständige Lizenzprüfung, Installer und Auto-Update.
6. **Qualitätssicherung:** Plattformspezifische Live-Tests, Berechtigungsdialoge und Regressionstests für reale Webseiten und YouTube.

Die vollständige, laufend gepflegte Aufgabenliste steht in [ARBEITSANWEISUNG.md](ARBEITSANWEISUNG.md). Datenschutz-Anforderungen und Abnahmekriterien stehen in [PRIVACY-UND-INHALTSKONTROLLE.md](PRIVACY-UND-INHALTSKONTROLLE.md).
