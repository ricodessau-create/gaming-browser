# Andromeda Browser

This project is intended to remain closed-source. **The repository is currently public and must be made Private before proprietary source or release artifacts are published.** This work has not changed repository visibility.

Andromeda is a Windows-first gaming browser project focused on reducing avoidable browser resource use while protecting active media, calls, and user-selected background tabs.

## Repository layout

- `gaming-browser/apps/desktop` — React + TypeScript desktop UI.
- `gaming-browser/native/browser-host` — Rust native host entry point.
- `gaming-browser/crates/browser-core` — browser state and tab model.
- `gaming-browser/crates/game-engine` — explicit game-process/profile matching.
- `gaming-browser/crates/resource-manager` — deterministic tab resource policy.
- `gaming-browser/crates/ipc-contract` — versioned native IPC messages.
- `gaming-browser/crates/network-engine` — download policy model.
- `gaming-browser/crates/session-manager` — session data model.
- `gaming-browser/crates/licensing` — local licensing state model.

## Current status

The native host and resource-policy crates are being established. CEF is not integrated, so this repository does not yet produce a usable browser. See [the product and engineering target](gaming-browser/docs/PRODUCT_AND_ENGINEERING_TARGET.md) and [CEF integration requirements](gaming-browser/docs/CEF_INTEGRATION.md).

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
