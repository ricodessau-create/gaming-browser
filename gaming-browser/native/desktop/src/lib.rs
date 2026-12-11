#![forbid(unsafe_code)]

//! Andromeda Desktop: ein Fenster mit mehreren Webviews.
//!
//! * Webview `ui`: die eigene Oberfläche (React). Nur sie darf Befehle an den
//!   Rust-Kern schicken (siehe `capabilities/ui.json`).
//! * Je Tab eine Webview `tab-<id>` für die echte Webseite. Sie hat **keinerlei**
//!   Zugriff auf die IPC-Schnittstelle.
//!
//! Der Browser-Host (`browser_host::Host`) ist die einzige Quelle der Wahrheit.
//! Diese Datei gleicht nur die nativen Webviews mit seinem Zustand ab.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};
use std::thread;

use browser_host::Host;
use ipc_contract::{Command, Response, StateDto, TabDto};
use licensing::Edition;
use network_engine::{strip_tracking_params, upgrade_to_https};
use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::window::WindowBuilder;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl, Window,
};
use url::Url;

const UI_LABEL: &str = "ui";
const MAIN_WINDOW: &str = "main";
const MAX_VIEWPORT: f64 = 16_384.0;

#[derive(Debug, Clone, Copy, Default)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Default)]
struct Pages {
    /// Fläche, die die UI für Webseiten freihält (logische Pixel).
    bounds: Option<Bounds>,
    /// Tab-ID → zuletzt in der Webview geladene URL.
    loaded: HashMap<String, String>,
}

struct AppState {
    host: Mutex<Host>,
    pages: Mutex<Pages>,
    /// Sorgt dafür, dass immer nur ein Befehl samt Abgleich läuft.
    serial: Mutex<()>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn page_label(tab_id: &str) -> String {
    format!("tab-{tab_id}")
}

fn is_web_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// Führt einen Befehl aus, gleicht die Webviews ab und informiert die UI.
fn apply(app: &AppHandle, command: Command) -> Response {
    apply_with(app, command, None)
}

/// Wie [`apply`]. `loaded` markiert vorab, dass eine Webview diese URL bereits
/// selbst geladen hat (Link-Klick), damit sie nicht erneut navigiert wird.
fn apply_with(app: &AppHandle, command: Command, loaded: Option<(String, String)>) -> Response {
    let state = app.state::<AppState>();
    let _serial = lock(&state.serial);

    if let Some((tab_id, url)) = loaded {
        lock(&state.pages).loaded.insert(tab_id, url);
    }

    let (response, snapshot) = {
        let mut host = lock(&state.host);
        let response = host.handle(command);
        let snapshot = match host.handle(Command::GetState) {
            Response::State(snapshot) => Some(snapshot),
            _ => None,
        };
        (response, snapshot)
    };

    if let Some(snapshot) = snapshot {
        sync_pages(app, &snapshot);
        let _ = app.emit_to(UI_LABEL, "host-state", &snapshot);
    }

    response
}

/// Webview-Callbacks laufen auf dem Haupt-Thread. Befehle daraus immer in einem
/// eigenen Thread ausführen, sonst droht ein Deadlock beim Erzeugen von Webviews.
fn apply_later(app: &AppHandle, command: Command) {
    let app = app.clone();
    thread::spawn(move || {
        apply(&app, command);
    });
}

fn current_tab_url(app: &AppHandle, tab_id: &str) -> Option<String> {
    let state = app.state::<AppState>();
    let mut host = lock(&state.host);

    match host.handle(Command::GetState) {
        Response::State(snapshot) => snapshot
            .tabs
            .into_iter()
            .find(|tab| tab.id == tab_id)
            .map(|tab| tab.url),
        _ => None,
    }
}

/// Entscheidet, ob eine Webview zu `url` navigieren darf.
fn allow_navigation(app: &AppHandle, tab_id: &str, url: &Url) -> bool {
    // Nur Webadressen: kein file:, data:, javascript:, tauri: usw.
    if !matches!(url.scheme(), "http" | "https") {
        return url.as_str() == "about:blank";
    }

    // Tracking entfernen und HTTP auf HTTPS anheben. Bei einer Änderung wird die
    // ursprüngliche Navigation abgebrochen und die bereinigte gestartet.
    let clean = upgrade_to_https(&strip_tracking_params(url));
    if clean != *url {
        let app = app.clone();
        let tab_id = tab_id.to_string();
        thread::spawn(move || {
            if let Some(webview) = app.get_webview(&page_label(&tab_id)) {
                let _ = webview.navigate(clean);
            }
        });
        return false;
    }

    // Die Seite navigiert selbst (Link-Klick): Host-Zustand nachziehen.
    let app = app.clone();
    let tab_id = tab_id.to_string();
    let target = url.to_string();
    thread::spawn(move || {
        if current_tab_url(&app, &tab_id).as_deref() != Some(target.as_str()) {
            apply_with(
                &app,
                Command::Navigate {
                    tab_id: tab_id.clone(),
                    input: target.clone(),
                },
                Some((tab_id, target)),
            );
        }
    });

    true
}

fn create_page(app: &AppHandle, window: &Window, tab: &TabDto, bounds: Bounds) {
    let Ok(url) = tab.url.parse::<Url>() else {
        return;
    };

    let nav_app = app.clone();
    let nav_tab = tab.id.clone();
    let load_app = app.clone();
    let load_tab = tab.id.clone();
    let title_app = app.clone();
    let title_tab = tab.id.clone();
    let window_app = app.clone();

    let builder = WebviewBuilder::new(page_label(&tab.id), WebviewUrl::External(url))
        .on_navigation(move |url| allow_navigation(&nav_app, &nav_tab, url))
        .on_page_load(move |_webview, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                apply_later(
                    &load_app,
                    Command::FinishLoading {
                        tab_id: load_tab.clone(),
                        title: String::new(),
                        success: true,
                    },
                );
            }
        })
        .on_document_title_changed(move |_webview, title| {
            apply_later(
                &title_app,
                Command::FinishLoading {
                    tab_id: title_tab.clone(),
                    title,
                    success: true,
                },
            );
        })
        // Popups werden nie automatisch geöffnet; Webadressen landen in einem neuen Tab.
        .on_new_window(move |url, _features| {
            if matches!(url.scheme(), "http" | "https") {
                apply_later(
                    &window_app,
                    Command::CreateTab {
                        url: Some(url.to_string()),
                    },
                );
            }
            NewWindowResponse::Deny
        });

    match window.add_child(
        builder,
        LogicalPosition::new(bounds.x, bounds.y),
        LogicalSize::new(bounds.width, bounds.height),
    ) {
        Ok(webview) => deny_permission_requests(&webview),
        Err(error) => eprintln!(
            "Webview für Tab {} konnte nicht erzeugt werden: {error}",
            tab.id
        ),
    }
}

/// Datenschutz: Webseiten dürfen Kamera, Mikrofon, Standort, Benachrichtigungen usw.
/// nicht anfragen – jede Berechtigungsanfrage wird ohne Rückfrage abgelehnt.
#[cfg(target_os = "linux")]
fn deny_permission_requests(webview: &tauri::Webview) {
    use webkit2gtk::{PermissionRequestExt, WebViewExt};
    if let Err(error) = webview.with_webview(|platform| {
        platform
            .inner()
            .connect_permission_request(|_view, request| {
                request.deny();
                true
            });
    }) {
        eprintln!("Berechtigungssperre konnte nicht gesetzt werden: {error}");
    }
}

// TODO(Windows/macOS): WebView2 `PermissionRequested` bzw. WKUIDelegate analog sperren.
#[cfg(not(target_os = "linux"))]
fn deny_permission_requests(_webview: &tauri::Webview) {}

fn place(webview: &Webview, bounds: Bounds) {
    let _ = webview.set_position(LogicalPosition::new(bounds.x, bounds.y));
    let _ = webview.set_size(LogicalSize::new(bounds.width, bounds.height));
}

/// Gleicht die nativen Webseiten-Webviews mit dem Zustand des Hosts ab.
fn sync_pages(app: &AppHandle, snapshot: &StateDto) {
    let Some(window) = app.get_window(MAIN_WINDOW) else {
        return;
    };

    let state = app.state::<AppState>();
    let mut pages = lock(&state.pages);

    let live: HashSet<&str> = snapshot.tabs.iter().map(|tab| tab.id.as_str()).collect();
    let stale: Vec<String> = pages
        .loaded
        .keys()
        .filter(|id| !live.contains(id.as_str()))
        .cloned()
        .collect();

    for id in stale {
        if let Some(webview) = app.get_webview(&page_label(&id)) {
            let _ = webview.close();
        }
        pages.loaded.remove(&id);
    }

    let bounds = pages.bounds;

    for tab in &snapshot.tabs {
        let name = page_label(&tab.id);

        if !is_web_url(&tab.url) {
            // Startseite oder interne Seite: keine Webseite anzeigen.
            if pages.loaded.remove(&tab.id).is_some() {
                if let Some(webview) = app.get_webview(&name) {
                    let _ = webview.close();
                }
            }
            continue;
        }

        match pages.loaded.get(&tab.id).cloned() {
            None => {
                create_page(app, &window, tab, bounds.unwrap_or_default());
                pages.loaded.insert(tab.id.clone(), tab.url.clone());
            }
            Some(last) if last != tab.url => {
                if let (Some(webview), Ok(url)) = (app.get_webview(&name), tab.url.parse::<Url>()) {
                    let _ = webview.navigate(url);
                }
                pages.loaded.insert(tab.id.clone(), tab.url.clone());
            }
            Some(_) => {}
        }

        if let Some(webview) = app.get_webview(&name) {
            match bounds {
                Some(bounds) if tab.is_active => {
                    place(&webview, bounds);
                    let _ = webview.show();
                }
                _ => {
                    let _ = webview.hide();
                }
            }
        }
    }
}

/// Einziger Befehlskanal der Oberfläche zum Kern.
#[tauri::command]
async fn host_command(app: AppHandle, command: Command) -> Response {
    apply(&app, command)
}

/// Die UI meldet, welche Fläche für Webseiten frei ist (logische Pixel).
#[tauri::command]
async fn set_page_bounds(
    app: AppHandle,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let valid = [x, y, width, height].iter().all(|value| value.is_finite())
        && x >= 0.0
        && y >= 0.0
        && (1.0..=MAX_VIEWPORT).contains(&width)
        && (1.0..=MAX_VIEWPORT).contains(&height);

    if !valid {
        return Err("Ungültige Maße für die Seitenfläche".to_string());
    }

    lock(&app.state::<AppState>().pages).bounds = Some(Bounds {
        x,
        y,
        width,
        height,
    });
    apply(&app, Command::GetState);

    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![host_command, set_page_bounds])
        .setup(|app| {
            let session_path = app
                .path()
                .app_data_dir()
                .ok()
                .map(|dir| dir.join("session.json"));

            app.manage(AppState {
                host: Mutex::new(Host::new(session_path, Edition::Free)),
                pages: Mutex::new(Pages::default()),
                serial: Mutex::new(()),
            });

            let window = WindowBuilder::new(app, MAIN_WINDOW)
                .title("Andromeda Browser")
                .inner_size(1280.0, 800.0)
                .min_inner_size(900.0, 600.0)
                .decorations(false)
                .build()?;

            let size = window
                .inner_size()?
                .to_logical::<f64>(window.scale_factor()?);

            window.add_child(
                WebviewBuilder::new(UI_LABEL, WebviewUrl::App("index.html".into())).auto_resize(),
                LogicalPosition::new(0.0, 0.0),
                size,
            )?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Andromeda konnte nicht gestartet werden");
}
