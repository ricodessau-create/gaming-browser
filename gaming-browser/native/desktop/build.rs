fn main() {
    // Nur diese Befehle gibt es überhaupt. Zugriff darauf erlaubt zusätzlich
    // nur capabilities/ui.json – und dort nur der Webview "ui".
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["host_command", "set_page_bounds"]),
    ))
    .expect("tauri-build fehlgeschlagen");
}
