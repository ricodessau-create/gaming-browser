#![forbid(unsafe_code)]
//! Browser-Host als Prozess: liest pro Zeile einen JSON-Befehl von stdin und
//! schreibt pro Zeile eine JSON-Antwort nach stdout.
//!
//! Aufruf: `browser-host [--session <pfad>]`
//! Damit kann die Oberfläche (z. B. als Tauri-Sidecar) den Kern ansprechen.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use browser_host::Host;
use ipc_contract::{Command, Response};
use licensing::Edition;

fn session_path_from_args() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        if arg == "--session" {
            return args.next().map(PathBuf::from);
        }
    }

    None
}

fn main() -> io::Result<()> {
    let session_path = session_path_from_args();
    // Auch der Entwicklungs-Host muss Sitzungs- und Privacy-Daten verschlüsseln.
    // Ohne verfügbaren Schlüssel wird nicht stillschweigend im Klartext gespeichert.
    let key = session_path
        .as_ref()
        .map(|path| {
            let directory = path.parent().unwrap_or_else(|| std::path::Path::new("."));
            secure_store::default_key(directory).map_err(|error| {
                io::Error::other(format!(
                    "Sicherer Speicherschlüssel nicht verfügbar: {error}"
                ))
            })
        })
        .transpose()?;
    let mut host = Host::with_key(session_path, Edition::Free, key);

    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Command>(&line) {
            Ok(command) => host.handle(command),
            Err(error) => Response::Error {
                message: format!("Ungültiger Befehl: {error}"),
            },
        };

        let json = serde_json::to_string(&response).unwrap_or_else(|_| {
            r#"{"type":"error","payload":{"message":"Serialisierung fehlgeschlagen"}}"#.to_string()
        });

        writeln!(stdout, "{json}")?;
        stdout.flush()?;
    }

    Ok(())
}
