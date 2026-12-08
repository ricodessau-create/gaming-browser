# CEF integration boundary

## Pinned engine

- Rust bindings: `cef = 158.1.0+158.0.7` from the maintained `tauri-apps/cef-rs` project.
- Chromium/CEF runtime: CEF 158.0.7, x64 Windows for the first target.
- The version is pinned exactly in the workspace manifest. Do not float this dependency.
- CEF's own automated builds provide the matching binary distribution. The Rust bindings download/extract the matching runtime when `CEF_PATH` is not configured.

This is a deliberate choice over older archived Rust wrappers: the selected bindings are actively versioned alongside current CEF and expose the CEF C API through Rust wrappers. CEF and Chromium security updates must be tracked and upgraded deliberately.

## Current implementation status

The native host now links the pinned CEF bindings and contains the first real CEF browser-process bootstrap. It creates a Chromium browser window and can take an initial URL from `--url=`. The initial host is an engine integration milestone, not yet the finished Andromeda browser shell.

**Sandbox limitation:** the current executable is development-only and explicitly sets CEF `no_sandbox`. Release builds are compile-blocked until the Windows sandbox bootstrap, helper/subprocess layout, and packaged sandbox behavior are implemented and tested. Do not distribute this development executable.

## Required packaging and security work

The selected CEF distribution must be pinned to an exact upstream release and checksum. The build must:

1. Acquire the official CEF binary distribution for the target Windows architecture in a reproducible build step.
2. Keep downloaded CEF binaries and generated build output out of Git.
3. Package the required CEF DLLs, resources, locales, subprocess executable, and platform-specific assets beside the application.
4. Include CEF/Chromium third-party notices and all applicable license texts in the installer and about/legal screen.
5. Keep CEF callbacks and reference-counted objects behind a native adapter; do not expose CEF types to the React UI or general browser-core crate.
6. Use a dedicated subprocess entry point and verify sandbox behavior in packaged builds.
7. Test clean installation, upgrade, uninstall, offline startup, crash recovery, GPU fallback, audio/video, WebRTC, PiP, and multiple renderer processes.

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
