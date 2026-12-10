# Gaming Features Reference

This document maps every gaming feature in Andromeda to its inspiration source, the Rust crate that owns the policy, and the UI surface that exposes it.

## Design sources

| Feature | Inspired by | Honesty constraint |
| --- | --- | --- |
| CPU / RAM limiter + profiles | Opera GX Control | UI must not show "hard cap" unless `is_advertisable_hard_cap()` returns true (host must confirm OS enforcement first). |
| Network bandwidth limiter | Opera GX Network Limiter | Must NOT be advertised as a game-ping guarantee; only browser downloads are shaped. |
| Hot Tab Killer | Opera GX | Protected tabs (pinned, audio, video, WebRTC, PiP) are never silently paused. |
| Tab unload under memory pressure | Firefox tab discard | LRU-ordered, media-protected, restorable. |
| Shields (ad / tracker / HTTPS / fingerprint) | Brave Shields | All on by default; per-site override exposed in the UI. |
| Auto game-mode + game catalog | custom (Andromeda) | Catalog is a default seed; users can add their own profiles. |
| Gaming sidebar | Opera GX sidebar | Panels are configurable web URLs; native narrow webviews ship with CEF. |

## Rust crate responsibilities

### resource-manager

- `PerformanceProfile` (LowEnd / Balanced / HighEnd) — background-tab aggressiveness.
- `TabSignals` + `is_protected()` — pinned / audio / video / WebRTC / PiP / user-whitelisted.
- `ResourcePolicy` + `decide_tab_action()` — KeepActive / ProtectMedia / Throttle / Suspend / Discard.
- `ResourceLimits` + `ResourceLimitsOverride` — CPU core cap + RAM cap, per-profile defaults, `with_overrides()`, `is_advertisable_hard_cap()`.
- `MemoryPressure` (Nominal / Moderate / Critical) + `classify()` + `requires_unload()`.
- `TabResourceSnapshot` + `rank_hot_tabs()` — combined CPU% + GiB score, descending, protected tabs excluded.
- `select_tabs_to_unload()` — LRU-ordered, protected tabs skipped, budget-limited.

### network-engine

- `BandwidthLimit` — bytes/sec cap or unlimited.
- `NetworkProfile` (GamingPriority / Balanced / Unlimited) + `default_limit()`.
- `effective_bandwidth()` — user override replaces profile default only when `Some`.
- `per_tab_throttle()` — browser-wide cap divided across active download tabs, with a floor.
- `DownloadPriority` (Background / Normal / UserInitiated) + `DownloadSchedule::should_start_now()` — game-mode-aware scheduling (UserInitiated proceeds, others defer).

### game-engine

- `GameProcess` + `GameProfile::matches()` — case-insensitive executable matching, path-agnostic.
- `detect_game()` — first-match detection across running processes.
- `known_games()` — built-in catalog: CS2, Dota 2, Valorant, LoL, Fortnite, Apex Legends, Overwatch 2, Cyberpunk 2077, Elden Ring, Minecraft (Java).
- `AutoGameModeConfig` + `decide_auto_game_mode()` — pure function: returns `enable_game_mode` + `matched_game_id` when auto mode is on and a known game is detected.

### ipc-contract

- `HostCommand` — tab management + gaming control (SetPerformanceProfile, SetCpuLimit, SetRamLimit, SetBandwidthLimit, SetNetworkProfile, SetEmergencyMode, SetAutoGameMode, SetShieldSettingsForActiveTab, PauseTab, UnloadTab, RestoreTab, SetGamingSidebar, OpenSidebarPanel).
- `HostEvent` — ResourceSnapshot, GameDetection, TabUnloaded, ShieldSettingsChanged, AutoGameModeTriggered.
- `ShieldSettings` — block_ads, block_trackers, enforce_https, block_fingerprinting (all default true).
- `GamingSidebarPanel` — id, name, url, icon_kind.
- `TabResourceMetric` + `ResourceSnapshot` — per-tab + browser-wide resource metrics.
- `decode_command` / `decode_event` / `encode_command` / `encode_event` — symmetric IPC boundary with protocol-version validation + size limit.

### browser-core

- `BrowserTab` — shield_settings, last_used_ticks, cpu_percent, ram_bytes, is_paused (Hot Tab Killer), is_unloaded (Firefox-style).
- `BrowserState` — performance_profile, cpu/ram/bandwidth overrides, network_profile, emergency_mode, auto_game_mode_enabled, matched_game_id, gaming_sidebar_panels.
- Mutators: `set_performance_profile`, `set_cpu/ram/bandwidth_limit_override`, `set_network_profile`, `set_emergency_mode`, `set_auto_game_mode`, `set_matched_game`, `set_gaming_sidebar`, `set_shield_settings`, `pause_tab` / `resume_tab`, `unload_tab` / `restore_unloaded_tab`.

### licensing

- `GamingTier` (Free / Pro / Elite) + `GamingFeature` enum.
- `GamingTier::enables()` — Free: GameModeToggle + PerformanceProfiles + ShieldPerSiteOverride; Pro: + AutoGameMode + HotTabKiller; Elite: + GamingSidebar.

### session-manager

- `SessionTab` — shield_settings, was_paused, was_unloaded (persisted across restarts).
- `BrowserSession` — gaming_sidebar_panels (persisted sidebar config).

## UI surfaces

### Toolbar Game-Mode button + popup
Quick state (game mode on/off, profile, CPU/RAM/bandwidth limits, detected game) + shortcuts to the control center and resource monitor + a "simulate Valorant detection" toggle for the auto-game-mode demo.

### Game-Mode-Kontrollzentrum (modal)
- Performance profile selector (Low / Balanced / High) — seeds the limiter defaults.
- CPU limiter slider (0–16 cores, 0 = unlimited).
- RAM limiter slider (0–16 GiB, 0 = unlimited).
- Bandwidth limiter slider (0–20 MB/s, 0 = unlimited) with explicit "no ping guarantee" warning.
- Network profile selector (Gaming-Prio / Balanced / Unbegrenzt).
- Auto-Game-Mode toggle.
- Emergency-Mode toggle.
- Brave Shields grid (block_ads / block_trackers / enforce_https / block_fingerprinting) for the active tab.

### Ressourcenmonitor (modal)
- Live totals (CPU %, RAM, active tab count).
- Hot Tab Killer ranking — top resource tabs with Pause / Entladen actions (pinned + media tabs excluded).
- Full per-tab breakdown with per-tab pause / resume / unload / restore controls.

### Tab strip
- Pinned / muted / paused / unloaded indicators.
- CPU% pip per live tab.
- Play button on unloaded tabs (Firefox-style restore-on-click).

### Address bar
- Brave-style shield toggle (Shield / ShieldOff) — click to toggle shields for the active tab.
- HTTPS lock indicator when `enforce_https` is on.

### Gaming sidebar (right side)
- Discord / Twitch / YouTube Music / SoundCloud / Spotify panels.
- Opens the panel URL in the active tab for the prototype (native narrow webviews ship with CEF integration).

### Status bar
- Game-mode state + profile + emergency + auto-detect indicators.
- Live CPU% + RAM + version.

## Honesty contract

The product target requires "no fake controls or placeholder metrics in release builds." The implementation enforces this:

1. `ResourceLimits::is_advertisable_hard_cap()` returns false until the host confirms OS-level enforcement.
2. `BandwidthLimit` is documented as browser-download-only, not a ping guarantee.
3. `TabSignals::is_protected()` is checked before any automatic throttle / suspend / discard, so media, calls, and pinned tabs are never silently paused.
4. `MemoryPressure::requires_unload()` gates the LRU unload selector.
5. The resource monitor shows mock metrics until CEF per-tab signals are connected; the UI explicitly labels this in the engine-notice.
