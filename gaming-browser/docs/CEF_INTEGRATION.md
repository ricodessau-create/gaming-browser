# CEF integration boundary

## Status

CEF is **not integrated** in this repository yet. The desktop React application is currently a UI prototype and the Rust host deliberately exits with a clear diagnostic instead of pretending that web pages can be rendered.

## Required integration contract

The selected CEF distribution must be pinned to an exact upstream release and checksum. The build must:

1. Acquire the official CEF binary distribution for the target Windows architecture in a reproducible build step.
2. Keep downloaded CEF binaries and generated build output out of Git.
3. Package the required CEF DLLs, resources, locales, subprocess executable, and platform-specific assets beside the application.
4. Include the CEF/Chromium third-party notices and all applicable license texts in the installer and about/legal screen.
5. Keep CEF callbacks and reference-counted objects behind a native adapter; do not expose CEF types to the React UI or general browser-core crate.
6. Use a dedicated subprocess entry point and verify sandbox behavior in packaged builds.
7. Test clean installation, upgrade, uninstall, offline startup, crash recovery, GPU fallback, audio/video, WebRTC, PiP, and multiple renderer processes.

## Why the version is not guessed here

A CEF version is a security-sensitive Chromium pin. Selecting a version without checking its current security support, Windows toolchain compatibility, binary availability, and licensing notices would create a false sense of safety. Pin it as part of the first engine integration change and update it through a documented security-update process.

## Required native adapter responsibilities

- CEF initialization and shutdown lifecycle.
- Browser creation, navigation, focus, resize, close, and popup policy.
- Request-context/profile separation and permission callbacks.
- Browser-process message routing with strict schema validation.
- Per-tab media and lifecycle signals for the resource manager.
- Download lifecycle and cancellation.
- Renderer crash detection and tab recovery.
- GPU process failure handling and software fallback.

No browser feature is complete until the adapter drives a real CEF browser instance and the relevant Windows acceptance tests pass.
