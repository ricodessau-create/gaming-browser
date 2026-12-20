# Datenschutz- und Inhaltskontrolle

Stand: 20.12.2026  
Projekt: Andromeda Browser

## Ziel

Andromeda erhält eine vom Nutzer kontrollierte Datenschutz- und Inhaltsverwaltung. Schutzfunktionen dürfen nicht pauschal unveränderbar sein: Der Nutzer entscheidet global und bei Bedarf je Website, welche Funktionen erlaubt sind. Unsichere Funktionen sind standardmäßig deaktiviert bzw. eingeschränkt.

Eine sichtbare Einstellung darf erst als fertig gelten, wenn sie im nativen Webview tatsächlich durchgesetzt, gespeichert, beim Neustart wiederhergestellt und getestet wird. Reine UI-Schalter ohne wirksame Durchsetzung sind ausdrücklich nicht ausreichend.

## Bedienkonzept

### Schutzprofile
- **Aus:** Inhaltsfilterung deaktiviert.
- **Standard:** bekannte Werbung und Tracker blockieren; normale Website-Funktionen bleiben nutzbar.
- **Strikt:** zusätzliche Einschränkung von Drittanbieter-Skripten und weiteren Tracking-Ressourcen; mögliche Website-Brüche werden erklärt.
- **Benutzerdefiniert:** einzelne Regeln und Berechtigungen frei konfigurieren.

Profile sind Startpunkte. Änderungen im benutzerdefinierten Profil werden nicht durch spätere Profilwechsel unbemerkt überschrieben; die UI muss klar anzeigen, welches Profil aktiv ist.

### Globale Website-Einstellungen

Jede Option erhält einen verständlichen Namen, eine kurze Erklärung, einen eigenen Schieberegler und einen sicheren Standardwert:
- JavaScript ausführen
- Cookies insgesamt zulassen
- Drittanbieter-Cookies zulassen
- Bilder laden
- Pop-ups zulassen
- automatische Medienwiedergabe zulassen
- Zwischenablage lesen/schreiben
- WebRTC-Verbindungen zulassen
- Fingerprinting-Schutz aktivieren
- Kamera, Mikrofon, Standort und Benachrichtigungen erlauben
- automatische Downloads zulassen

Nicht jede WebView-Engine bietet für jede Funktion dieselbe API. Vor dem Aktivieren eines Reglers muss die jeweilige Plattformimplementierung nachgewiesen sein. Nicht unterstützte Funktionen werden als nicht verfügbar angezeigt und dürfen nicht fälschlich als geschützt oder freigegeben erscheinen.

### Website-Ausnahmen
- Globale Vorgabe gilt, sofern keine Website-Ausnahme existiert.
- Pro Website können einzelne Einstellungen überschrieben werden.
- Berechtigungen wie Kamera, Mikrofon und Standort sollen zusätzlich eine einmalige Freigabe, eine Freigabe für diese Sitzung oder eine dauerhafte Website-Freigabe anbieten.
- Ausnahmen werden nach normalisiertem Origin (Schema, Host, Port) gespeichert, nicht nur nach einem frei eingegebenen Hostnamen.
- Nutzer können jede Ausnahme einsehen und widerrufen.
- Privatmodus darf keine dauerhaften Website-Ausnahmen schreiben.

## Werbe-, Tracking- und Inhaltsfilter

### Filterfunktionen
- Werbenetzwerke blockieren
- Tracker und Analyse-Endpunkte blockieren
- Social-Media-Tracking kontrollieren
- Drittanbieter-Skripte und -Frames im Strikt-Profil einschränken
- bekannte Malware-/Phishing-Domains über gepflegte Listen blockieren
- kosmetische Regeln zum Ausblenden von Werbeelementen
- Cookie-Banner-Regeln nur dort anwenden, wo die Entscheidung sicher und nachvollziehbar ist

### Filterlisten
- EasyList und EasyPrivacy als primäre, getrennte Quellen prüfen.
- Listen mit Quelle, Lizenz, Abrufdatum, Version/Hash und letzter erfolgreicher Aktualisierung verwalten.
- Downloads nur über HTTPS; Größen- und Zeitlimits, Parserlimits und atomare Aktualisierung.
- Fehlerhafte oder nicht erreichbare Aktualisierungen dürfen die zuletzt gültige Liste nicht zerstören.
- Filterparser muss unterstützte und nicht unterstützte Regeltypen dokumentieren; keine stillschweigende Behauptung vollständiger Kompatibilität.
- Filterlisten dürfen keine beliebigen Skripte oder ausführbaren Inhalte nachladen.

### YouTube

YouTube ist ein explizites Kompatibilitäts- und Regressionstestziel. YouTube liefert Teile der Werbung über Infrastruktur aus, die auch für Videowiedergabe genutzt wird; pauschales Blockieren gemeinsamer Video-/Werbehosts kann Videos beschädigen. Daher:
- keine pauschale Sperre gemeinsamer Video-/Werbehosts
- gezielte, gepflegte YouTube-Regeln und kosmetische Selektoren
- Tests für Startwerbung, Mid-Roll-Situationen, Shorts, Suche, Anmeldung und normale Wiedergabe
- bei Änderungen an YouTube Regeln zeitnah aktualisieren
- keine 100-Prozent-Garantie versprechen; YouTube ändert Auslieferung und Anti-Adblock-Verhalten regelmäßig
- bei erkannter Anti-Adblock-Seite keine Schutzfunktion heimlich deaktivieren; Nutzer transparent informieren

## Technische Architektur

1. **Policy-Modell im Rust-Kern:** typisierte, versionierte Einstellungen mit sicheren Defaults.
2. **Persistenz:** globale Einstellungen und Website-Ausnahmen verschlüsselt mit dem vorhandenen secure_store-Schlüssel speichern; atomare Schreibvorgänge; Migrationen versionieren.
3. **IPC:** ausschließlich typisierte Befehle und DTOs; Webseiten-Webviews behalten weiterhin keinen IPC-Zugriff.
4. **Native Durchsetzung:** Adapter pro Plattform (WebKitGTK, WKWebView, WebView2). Die gemeinsame Policy-Entscheidung bleibt in network-engine.
5. **UI:** globale Regler, Schutzprofil, Website-Ausnahmen und Berechtigungsdialoge; Status zeigt an, ob eine Option auf der aktuellen Plattform wirklich durchgesetzt wird.
6. **Tests:** Unit-Tests für Policy-Präzedenz und Defaults, Integrationstests pro Plattform, Regressionstests für normale Website-Funktion und YouTube.

## Umsetzungsstand und Reihenfolge

- [x] Policy-Datenmodell mit sicheren Defaults, Origin-Ausnahmen und Unit-Tests.
- [x] Verschlüsselte Speicherung mit dem vorhandenen secure_store-Schlüssel und Privatmodus-Sperre.
- [x] Typisierte IPC-Befehle sowie UI für globale Einstellungen und Website-Ausnahmen.
- [x] Erste native Linux/WebKit-Durchsetzung für JavaScript, Bilder, Zwischenablage und automatische JavaScript-Pop-ups.
- [ ] Restliche native Durchsetzung pro Plattform – zentraler nächster Arbeitsschritt.
- [ ] Native Berechtigungsverwaltung: Kamera, Mikrofon, Standort und Benachrichtigungen; einmalig/Sitzung/dauerhaft.
- [ ] Cookies, Drittanbieter-Cookies, Autoplay, WebRTC und automatische Downloads pro Plattform kontrollieren.
- [ ] Windows-WebView2- und macOS-WKWebView-Adapter für Policy und Filter implementieren.
- [ ] Filterengine mit getrennten Werbe-/Tracker-Kategorien und echten Trefferzählern.
- [ ] EasyList/EasyPrivacy-Download, Parser, Updateverwaltung und kosmetische Filter.
- [ ] YouTube-spezifische Regeln und plattformübergreifende Regressionstests.
- [ ] Fingerprinting-Schutz und Cookie-Banner-Regeln mit messbaren Tests.

## Abnahmekriterien
- Regler wirken tatsächlich, nicht nur optisch.
- Einstellungen bleiben nach Neustart erhalten und sind verschlüsselt gespeichert.
- Website-Ausnahmen überschreiben nur die ausdrücklich ausgewählten globalen Optionen.
- Widerruf wirkt sofort bzw. nach klar kommuniziertem Neuladen.
- Privatmodus hinterlässt keine dauerhaften Policy-Änderungen.
- Webseiten erhalten weiterhin keinerlei Zugriff auf die Browser-IPC.
- Standard-Webseiten und YouTube-Videowiedergabe werden bei jeder Filteränderung regressionsgetestet.
- CI bleibt auf Ubuntu, Windows und macOS grün; native Live-Tests werden getrennt dokumentiert.
