# Native UI development bootstrap

The native CEF host now opens the Andromeda desktop UI instead of an unrelated
example website.

## Run locally

Start the React/Vite UI from the `gaming-browser/` directory:

```powershell
npm install
npm run dev
```

In a second terminal, start the native host:

```powershell
cargo run --manifest-path Cargo.toml -p browser-host
```

The host's default URL is `http://127.0.0.1:5173/`, matching the Vite
development server's strict local binding.

## Override the UI URL

The CEF `--url` switch has highest priority. If it is not supplied, the host
uses `ANDROMEDA_UI_URL` when set; otherwise it falls back to the local Vite
server. This allows a future packaged build to point at its bundled UI without
changing the native host.

Example:

```powershell
$env:ANDROMEDA_UI_URL = "file:///C:/path/to/andromeda/dist/desktop/index.html"
cargo run --manifest-path Cargo.toml -p browser-host
```

## Current boundary

This change connects the CEF window to the React UI, but it does not yet
replace the UI's mock IPC transport. Native game-detection events, real
per-tab resource metrics, and commands still require the authenticated,
versioned host-to-renderer transport and CEF lifecycle integration. Release
builds also remain blocked until the CEF sandbox bootstrap is implemented.
