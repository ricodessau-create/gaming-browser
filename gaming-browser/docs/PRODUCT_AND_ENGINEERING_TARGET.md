# Andromeda Browser — Product & Engineering Target

## Product promise

A Windows-first desktop browser for gamers that remains useful on low-end PCs. It must keep essential background experiences (especially audio/video, chat, and selected sites) available while reducing avoidable browser work during gameplay. Performance controls must be measurable, reversible, and honest: never claim a hard CPU/RAM cap unless the implementation can enforce and verify it.

## Product principles

1. Gaming performance first, without breaking the web.
2. Media-aware resource management: protect active audio, video, calls, WebRTC, picture-in-picture, downloads explicitly allowed by the user, and pinned/whitelisted tabs.
3. Progressive performance profiles for low-end, balanced, and high-end systems.
4. Privacy and security enabled by default, with transparent per-site controls.
5. High-quality, deeply customizable visual design; animations must reduce or disable automatically under performance pressure.
6. No fake controls or placeholder metrics in release builds.
7. Chromium/CEF compatibility is the baseline; native Windows integration is responsible for system-aware behavior.

## Feature requirements

### Gaming and performance
- Automatic game detection (opt-in), manual Game Mode, and per-game profiles.
- Background-tab throttling and memory-pressure-based tab discard with restore.
- Per-tab resource visibility where the engine exposes reliable data; browser/process totals otherwise.
- Prioritization and protection for active media, calls, pinned tabs, and user exceptions.
- Download scheduling and configurable download bandwidth limits.
- Power-conscious mode for laptops and low-end hardware.
- Clear explanation of controls that are best-effort versus OS-enforced.
- One-click emergency mode to pause nonessential browser work.

### Browser essentials
- Real navigation, history, bookmarks, downloads, sessions, permissions, profiles, private windows, password integration strategy, find-in-page, printing, zoom, accessibility, keyboard shortcuts, and crash recovery.
- Tabs: pin, mute, duplicate, group, search, restore closed, unload/suspend, workspaces.
- Picture-in-picture, media controls, reader-friendly handling, and responsive modern web support.
- Extension support based on Chromium extension compatibility, subject to CEF capability and packaging validation.

### Privacy and security
- Tracker/ad blocking with maintained filter lists and user controls.
- HTTPS upgrade, cookie/site-data controls, permission prompts, anti-fingerprinting strategy, safe download warnings, certificate error handling, and secure update delivery.
- No silent telemetry. Any diagnostics must be opt-in and documented.
- Secrets/passwords must use Windows-protected storage; never plain-text files.

### Gamer experience
- Customizable themes, accent colors, wallpapers, optional effects and sound packs.
- Sidebar integrations and user-configurable web panels.
- Gaming dashboard with library/shortcuts, game releases/news, streaming and community links.
- Resource monitor with clear source and refresh cadence for each metric.
- Video pop-out and always-on-top support where Windows allows it.

## Technical direction

- Windows desktop shell: native Rust host and explicit IPC contract.
- Browser engine: Chromium Embedded Framework (CEF), pinned to a tested version and distributed with all required runtime assets/licenses/notices.
- UI: React + TypeScript; UI communicates with native host through a versioned, validated IPC boundary.
- Native system integration: Windows APIs for process/job management, game detection, notifications, window management, and protected storage.
- Rust crates must have clear responsibilities and automated unit/integration tests.
- Keep engine-specific code behind adapters so upgrades do not leak through the product architecture.

### Performance implementation constraints

- Do not use a single global CPU cap as the primary Game Mode mechanism: it can throttle foreground browsing and media along with background work.
- Prefer Chromium background scheduling, timer throttling, renderer prioritization, tab lifecycle/discard, and Windows process priorities where supported.
- Protect active media and WebRTC sessions from automatic discard unless the user explicitly overrides.
- Use Windows Job Objects only after testing their process-tree semantics and failure modes; expose limits as enforceable only if measured.
- Network shaping must not be advertised as a game-ping guarantee. Start with browser download scheduling/throttling; broader traffic shaping requires a separately reviewed Windows networking design.
- GPU telemetry is hardware/driver dependent. Show unavailable rather than fabricated values.

## Definition of done

A feature is done only when it is implemented in the actual native browser, has automated tests where practical, is covered by documented manual QA, handles failure states, and has no inert UI controls. A successful React preview or Rust compile alone is not a browser release.

## Delivery sequence

1. Repository and workspace stabilization; build/test pipeline; threat model and architecture boundaries.
2. Native Windows host, CEF bootstrap, IPC, real navigation and lifecycle.
3. Browser essentials: tabs, history, bookmarks, downloads, permissions, sessions, crash recovery.
4. Game Mode and media-aware resource manager; measurable low-end profiles.
5. Privacy/security engine and extension strategy.
6. Gamer UX, integrations, customization and visual polish.
7. Performance, compatibility, security, accessibility, installer, signing/update strategy, and hardware QA.
8. Release only after the acceptance matrix passes on low-, mid-, and high-spec Windows hardware.

## Current repository baseline (2026-12-09)

The checked-in UI is a React prototype. The Rust workspace manifest references native/browser-host and several crates that are not present in the current tree. There is no CEF integration or real page rendering yet. These are foundational blockers, not finished features.
