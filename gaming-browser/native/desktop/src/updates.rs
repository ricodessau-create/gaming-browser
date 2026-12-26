//! Hält die Sperrliste aktuell. Es wird nur die öffentliche Liste per HTTPS abgerufen; dabei
//! werden keine Browserdaten gesendet.

use std::time::Duration;

use network_engine::{BLOCKLIST_MAX_BYTES, BLOCKLIST_URL};
use tauri::{AppHandle, Manager};

use crate::{AppState, Command, apply, later, lock};

const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Erst nach dem Start prüfen, damit er nicht gebremst wird.
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(20);

pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK_AFTER);
        loop {
            refresh(&app);
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !lock(&state.host).blocklist_outdated(MAX_AGE) {
        return;
    }
    match download() {
        Ok(text) => {
            if !lock(&state.host).update_blocklist(&text) {
                eprintln!("Sperrliste unbrauchbar, die bisherige bleibt.");
                return;
            }
            let app = app.clone();
            later(move || {
                apply(&app, Command::GetState);
            });
        }
        // Ohne Netz bleibt die bisherige Liste.
        Err(error) => eprintln!("Sperrliste nicht aktualisiert: {error}"),
    }
}

fn download() -> Result<String, ureq::Error> {
    ureq::get(BLOCKLIST_URL)
        .config()
        .https_only(true)
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .call()?
        .body_mut()
        .with_config()
        .limit(BLOCKLIST_MAX_BYTES)
        .read_to_string()
}
