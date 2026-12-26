//! Fortschritt und Abbrechen laufender Downloads. Die nativen Download-Objekte leben nur im
//! UI-Thread, deshalb liegt ihre Liste in einem `thread_local`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, Webview};

use crate::{AppState, Command, apply, later, lock};

const UPDATE_EVERY: Duration = Duration::from_millis(500);

struct Running {
    id: String,
    cancel: Rc<dyn Fn()>,
    reported: Option<Instant>,
}

thread_local! {
    static RUNNING: RefCell<HashMap<usize, Running>> = RefCell::new(HashMap::new());
}

/// Ordnet einen nativen Download unserem Listeneintrag zu und reicht den Stand weiter.
#[cfg(any(target_os = "linux", windows))]
fn progress(
    app: &AppHandle,
    key: usize,
    url: &str,
    received: u64,
    total: Option<u64>,
    cancel: impl FnOnce() -> Box<dyn Fn()>,
) {
    let update = RUNNING.with_borrow_mut(|running| {
        if !running.contains_key(&key) {
            let state = app.state::<AppState>();
            let id = lock(&state.pending_downloads).get(url).and_then(|ids| {
                ids.iter()
                    .find(|id| running.values().all(|other| &other.id != *id))
                    .cloned()
            })?;
            running.insert(
                key,
                Running {
                    id,
                    cancel: Rc::from(cancel()),
                    reported: None,
                },
            );
        }
        let entry = running.get_mut(&key)?;
        if entry.reported.is_some_and(|at| at.elapsed() < UPDATE_EVERY) {
            return None;
        }
        entry.reported = Some(Instant::now());
        Some(entry.id.clone())
    });
    let Some(id) = update else {
        return;
    };
    let app = app.clone();
    later(move || {
        let state = app.state::<AppState>();
        lock(&state.host).download_progress(&id, received, total);
        apply(&app, Command::GetState);
    });
}

#[cfg(any(target_os = "linux", windows))]
fn over(key: usize) {
    RUNNING.with_borrow_mut(|running| running.remove(&key));
}

/// Bricht den Download mit dieser Listen-ID ab. Hat er noch keine Daten geliefert, ist er
/// nur in der Liste abgebrochen und wird beim ersten Datenpaket gestoppt.
pub fn cancel(app: &AppHandle, id: String) {
    let _ = app.run_on_main_thread(move || {
        // Erst die Liste freigeben: WebView2 kann noch während `Cancel` das Ende melden,
        // das dieselbe Liste ändert.
        let cancel = RUNNING.with_borrow(|running| {
            running
                .values()
                .find(|entry| entry.id == id)
                .map(|entry| entry.cancel.clone())
        });
        if let Some(cancel) = cancel {
            cancel();
        }
    });
}

#[cfg(target_os = "linux")]
pub fn watch(app: &AppHandle, webview: &Webview) {
    use webkit2gtk::glib::object::ObjectType;
    use webkit2gtk::{DownloadExt, URIRequestExt, URIResponseExt, WebContextExt, WebViewExt};

    thread_local! {
        static CONTEXTS: RefCell<std::collections::HashSet<usize>> = RefCell::default();
    }

    let app = app.clone();
    let _ = webview.with_webview(move |platform| {
        let Some(context) = platform.inner().context() else {
            return;
        };
        // Die Webviews teilen sich den Kontext: nur einmal verbinden.
        if !CONTEXTS.with_borrow_mut(|seen| seen.insert(context.as_ptr() as usize)) {
            return;
        }
        context.connect_download_started(move |_, download| {
            let app = app.clone();
            let key = download.as_ptr() as usize;
            download.connect_received_data(move |download, _| {
                let Some(url) = download.request().and_then(|request| request.uri()) else {
                    return;
                };
                let total = download
                    .response()
                    .map(|response| response.content_length())
                    .filter(|length| *length > 0);
                // Schon vor dem ersten Datenpaket abgebrochen?
                let cancelled = cancelled_in_list(&app, &url);
                if cancelled {
                    download.cancel();
                    return;
                }
                let handle = download.clone();
                progress(
                    &app,
                    key,
                    &url,
                    download.received_data_length(),
                    total,
                    move || Box::new(move || handle.cancel()),
                );
            });
            download.connect_finished(move |_| over(key));
        });
    });
}

#[cfg(windows)]
pub fn watch(app: &AppHandle, webview: &Webview) {
    let app = app.clone();
    let _ = webview.with_webview(move |platform| {
        let report = move |transfer: webkit_filter::Transfer| {
            if transfer.over {
                over(transfer.key);
                return;
            }
            if cancelled_in_list(&app, &transfer.url) {
                (transfer.cancel)();
                return;
            }
            let cancel = transfer.cancel;
            progress(
                &app,
                transfer.key,
                &transfer.url,
                transfer.received,
                transfer.total,
                move || cancel,
            );
        };
        if let Err(error) = webkit_filter::install_downloads(&platform.controller(), report) {
            eprintln!("Download-Fortschritt nicht verfügbar: {error}");
        }
    });
}

/// Ob der nächste offene Download dieser Adresse in der Liste schon abgebrochen wurde.
#[cfg(any(target_os = "linux", windows))]
fn cancelled_in_list(app: &AppHandle, url: &str) -> bool {
    let state = app.state::<AppState>();
    let id = lock(&state.pending_downloads)
        .get(url)
        .and_then(|ids| ids.front().cloned());
    id.is_some_and(|id| lock(&state.host).download_cancelled(&id))
}

/// macOS: noch ohne Fortschritt und Abbrechen.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn watch(_app: &AppHandle, _webview: &Webview) {}
