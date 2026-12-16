# Arbeitsanweisung — Andromeda Browser fertigstellen

## Aktueller Stand

### Rust-Workspace (10 Crates, ~120 Tests)
- `resource-manager` ✓ — CPU/RAM-Limiter, Memory-Pressure, Hot-Tab-Ranking, LRU-Unload, Live-Speicherlesen
- `network-engine` ✓ — Bandbreiten-Limiter, Profile, Per-Tab-Throttle, Download-Scheduling
- `game-engine` ✓ — 10-Spiele-Katalog, Auto-Game-Mode, Live-Prozessscanning
- `ipc-contract` ✓ — 18 HostCommands, 5 HostEvents, encode/decode
- `browser-core` ✓ — Gaming-aware Tab-Modell + shield_integration Modul
- `shields-engine` ✓ — Ad-Blocking (22 Domains), Tracker-Blocking (24), HTTPS-Upgrade (26), Fingerprinting (8)
- `licensing` ✓ — Gaming-Tier Free/Pro/Elite
- `session-manager` ✓ — Session-Persistenz
- `native/browser-host` ✓ — CEF-Bootstrap + IPC-Server + Request-Interceptor

### React-UI ✓
- Game-Mode-Kontrollzentrum, Ressourcenmonitor, Toolbar-Popup, Gaming-Sidebar
- Shields-Toggles, Hot-Tab-Killer, IPC-Adapter (Mock + Real auto-detect)
- Startseite = https://ricodessau.de
- Echte SVG-Branding-Assets

## Offene Aufgaben (Priorität sortiert)

### 1. ipc-contract: ShieldEvaluation-Event hinzufügen
- Neues HostEvent: `ShieldEvaluation { host: String, ads_blocked: u32, trackers_blocked: u32, fingerprinting_blocked: u32, https_upgrades: u32 }`
- Neues HostCommand: `SetShieldOverride { host: String, settings: ShieldSettings }`
- Neues HostCommand: `RemoveShieldOverride { host: String }`
- Test: encode/decode Roundtrip für beide neuen Varianten

### 2. native/browser-host: ipc.rs erweitern
- `handle_command` um `SetShieldOverride` und `RemoveShieldOverride` erweitern
- `ShieldIntegration` als Parameter an `handle_command` durchreichen
- Tests für die neuen Command-Varianten

### 3. UI: Shield-Stats anzeigen
- Statusbar zeigt "X Werbung · Y Tracker blockiert" für aktive Seite
- Adressbar-Shield-Button zeigt Block-Zähler als Badge
- Game-Mode-Kontrollzentrum zeigt Rule-Counts (ads/tracker/fingerprinting/https)

### 4. ipc.ts: Neue Commands/Events ergänzen
- `SetShieldOverride` und `RemoveShieldOverride` als HostCommand aufnehmen
- `ShieldEvaluation` als HostEvent aufnehmen
- Mock-Transport: Block-Zähler simulieren

### 5. App.tsx: Shield-Override pro Host
- Im Shield-Grid des Kontrollzentrums: "Ausnahme für diese Site" Button
- send({ type: "set_shield_override", payload: { host, settings } }) beim Toggle

### 6. Doku: SHIELDS_ENGINE.md + GAMING_FEATURES.md
- Architektur-Diagramm (Request → Interceptor → ShieldEngine → Decision)
- Filter-Listen-Statistiken
- Per-Host-Override-Doku

### 7. CI-Verifikation
- cargo fmt --check, clippy -D warnings, cargo test --workspace
- npm run build (tsc + vite)
- Alle Tests grün

## Done-Kriterien
- Alle 7 Aufgaben abgearbeitet und gepusht
- CI läuft grün
- Live-Vorschau zeigt Shield-Stats
- PR #1 ist aktualisiert
