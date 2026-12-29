//! Fernsteuerung für `scripts/smoke.py`: ein JSON-Befehl je Zeile auf stdin, Antwort als
//! `@@{…}` auf stdout. Nur in Debug-Builds vorhanden und nur mit `ANDROMEDA_TESTKIT=1` aktiv.

use std::io::{BufRead, Write};

use ipc_contract::{Command, Response};
use tauri::AppHandle;

use crate::{apply, mark_sleeping_tabs};

pub fn start(app: &AppHandle) {
    if std::env::var_os("ANDROMEDA_TESTKIT").is_none() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let response = match serde_json::from_str::<Command>(&line) {
                Ok(command) => apply(&app, command),
                Err(error) => Response::Error {
                    message: format!("Unbekannter Testbefehl: {error}"),
                },
            };
            let response = match response {
                Response::State(mut state) => {
                    mark_sleeping_tabs(&app, &mut state);
                    Response::State(state)
                }
                other => other,
            };
            let reply = serde_json::to_string(&response).unwrap_or_default();
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "@@{reply}");
            let _ = out.flush();
        }
    });
}
