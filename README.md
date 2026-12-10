# Andromeda Browser

This project is intended to remain closed-source. **The repository is currently public and must be made Private before proprietary source or release artifacts are published.** This work has not changed repository visibility.

Andromeda is a Windows-first gaming browser project focused on reducing avoidable browser resource use while protecting active media, calls, and user-selected background tabs.

## Gaming features

Andromeda takes the best ideas from three browsers and combines them into one gaming-focused shell:

| Feature | Inspired by | Where it lives |
| --- | --- | --- |
| CPU / RAM limiter + Low / Balanced / High profiles | Opera GX Control | `resource-manager` + Game-Mode-Kontrollzentrum |
| Network bandwidth limiter (download throttle, no ping promise) | Opera GX Network Limiter | `network-engine` + Game-Mode-Kontrollzentrum |
| Hot Tab Killer — rank + pause + unload top-resource tabs | Opera GX | `resource-manager::rank_hot_tabs` + Ressourcenmonitor |
| Tab unload under memory pressure (LRU, media-protected) | Firefox tab discard | `resource-manager::select_tabs_to_unload` |
| Shields — ad / tracker / HTTPS / fingerprint blocking, on by default | Brave Shields | `browser-core::ShieldSettings` + address bar + modal |
| Auto game-mode + built-in game catalog (CS2, Valorant, LoL, …) | custom | `game-engine::known_games` + `decide_auto_game_mode` |
| Gaming sidebar (Discord, Twitch, YouTube Music, …) | Opera GX sidebar | `browser-core::GamingSidebarPanel` + right-side panel |
| Gaming tier (Free / Pro / Elite) feature gating | custom | `licensing::GamingTier` |
| Session persistence for shields + sidebar + paused/unloaded tabs | Firefox session restore | `session-manager::SessionTab` + `BrowserSession` |

See [Gaming Features Reference](gaming-browser/docs/GAMING_FEATURES.md) for the full design.

## Repository layout

- `gaming-browser/apps/desktop` — React + TypeScript desktop UI (browser shell + Game-Mode-Kontrollzentrum + Ressourcenmonitor + gaming sidebar).
- `gaming-browser/native/browser-host` — Rust native host entry point (CEF bootstrap).
- `gaming-browser/crates/browser-core` — gaming-aware browser state and tab model (shields, metrics, profiles, sidebar).
- `gaming-browser/crates/game-engine` — explicit game-process/profile matching + built-in catalog + auto game-mode decision.
- `gaming-browser/crates/resource-manager` — CPU/RAM limiter, memory pressure, hot-tab ranking, LRU tab-unload selection, per-profile defaults.
- `gaming-browser/crates/ipc-contract` — versioned native IPC messages (commands + events) for the gaming-mode control surface.
- `gaming-browser/crates/network-engine` — bandwidth limiter, network profiles, per-tab throttle, download scheduling.
- `gaming-browser/crates/session-manager` — session data model with shield + sidebar + paused/unloaded persistence.
- `gaming-browser/crates/licensing` — local licensing state model + gaming-tier feature gating.

## Current status

The native host links CEF and can open a browser window. The gaming-mode policy layer (resource-manager, network-engine, game-engine, ipc-contract, browser-core) is implemented with unit tests and wired into the React UI; metrics are mock-driven until CEF per-tab signals are connected. CEF sandbox bootstrap is still pending, so release builds are compile-blocked. See [the product and engineering target](gaming-browser/docs/PRODUCT_AND_ENGINEERING_TARGET.md), [CEF integration requirements](gaming-browser/docs/CEF_INTEGRATION.md), and [Gaming Features Reference](gaming-browser/docs/GAMING_FEATURES.md).

## Local checks

From `gaming-browser/`:

```powershell
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npm install
npm run build
```

CEF runtime acquisition, native rendering, installer packaging, signing, and hardware QA are not yet part of the build.
