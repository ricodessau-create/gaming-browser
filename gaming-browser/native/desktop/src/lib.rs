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

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, RwLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

mod memory;
mod shortcuts;
#[cfg(debug_assertions)]
mod testkit;
mod titles;
mod transfers;
mod updates;
mod usage;

use browser_host::{Host, RequestFilter};
use ipc_contract::{Command, Response, SidePanelDto, StateDto, TabDto};
use licensing::Edition;
use network_engine::{PageRules, PrivacySettings, SitePrivacyOverrides};
use network_engine::{strip_tracking_params, upgrade_to_https};
use shortcuts::Shortcut;
use tauri::webview::{
    DownloadEvent, NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse,
    WebviewBuilder,
};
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

/// Schutz vor Download-Salven. Bewusst eine eigene Sperre: Sie wird auf dem Haupt-Thread
/// genommen, während `pages` über blockierende Webview-Aufrufe hinweg gehalten wird.
#[derive(Default)]
struct DownloadGuard {
    /// Webview → Beginn ihres letzten Downloads.
    last: HashMap<String, Instant>,
    /// Adresse → abgewiesene Downloads, deren Abschlussmeldung zu ignorieren ist.
    refused: HashMap<String, u32>,
}

#[derive(Default)]
struct Pages {
    /// Fläche, die die UI für Webseiten freihält (logische Pixel).
    bounds: Option<Bounds>,
    /// Tab-ID → zuletzt in der Webview geladene URL.
    loaded: HashMap<String, String>,
    /// Tab-ID → Kennung des aktuell installierten Shields-Filters (`""` = keiner).
    filters: HashMap<String, String>,
    /// Ob die vorhandenen Seiten-Webviews im Privatmodus (nicht persistent) erzeugt wurden.
    private_mode: bool,
    /// Tab-ID → Datenschutz-Profil, mit dem die Webview erzeugt wurde.
    profiles: HashMap<String, PageProfile>,
    /// Tab-ID → zuletzt gesetzter Stumm-Zustand der Webview.
    muted: HashMap<String, bool>,
    /// Zuletzt an die Webview gegebene Limits (CPU in Prozent, Netz in Mbit/s).
    limits: HashMap<String, (Option<u8>, Option<u32>)>,
    /// Fläche der Seitenleiste.
    side_bounds: Option<Bounds>,
    /// Geöffnete Seiten der Seitenleiste; sie laufen versteckt weiter (Chat bleibt verbunden).
    side_loaded: HashSet<&'static str>,
    /// Tab-ID → letzter Zeitpunkt, an dem der Tab aktiv war.
    last_active: HashMap<String, Instant>,
    /// Tab-ID → Zoomfaktor (fehlt = 100 %).
    zoom: HashMap<String, f64>,
    /// Zuletzt geschlossene Adressen für Strg+Umschalt+T (nie aus dem Privatmodus).
    closed: Vec<String>,
    /// Schlafende Tabs: Webview geschlossen, Adresse bleibt; wird beim Aktivieren neu geladen.
    sleeping: HashSet<String>,
}

/// Erste Adresse einer neuen Webview. Geladen wird sie erst, wenn der Filter steht; ändert
/// sich das Ziel vorher, gilt das neue. Bis dahin darf nichts die Webview navigieren.
struct FirstLoad {
    /// Unterscheidet neu gebaute Webviews mit demselben Namen.
    id: u64,
    url: Url,
    /// Strikt: Der Filter ließ sich nicht installieren, die Seite bleibt leer.
    failed: bool,
}

/// Effektive Schalter der Website plus ausdrückliche Ausnahmen. Ändert sich das Profil,
/// wird die Webview neu erzeugt, damit nichts vom alten Stand weiterläuft.
#[derive(Debug, Clone, PartialEq)]
struct PageProfile {
    settings: PrivacySettings,
    overrides: SitePrivacyOverrides,
}

fn page_profile(app: &AppHandle, url: &str) -> PageProfile {
    let state = app.state::<AppState>();
    let host = lock(&state.host);
    let (settings, overrides) = Url::parse(url)
        .map(|url| host.page_privacy(&url))
        .unwrap_or_else(|_| {
            (
                host.privacy_policy().global.clone(),
                SitePrivacyOverrides::default(),
            )
        });
    PageProfile {
        settings,
        overrides,
    }
}

/// Zugriff wird nur gewährt, wenn die Website ausdrücklich freigegeben ist. Die globale
/// Vorgabe allein überlässt die Entscheidung der Engine (WebKitGTK lehnt dann ab).
fn permission_response(kind: PermissionKind, profile: &PageProfile) -> PermissionResponse {
    match permission_decision(kind, profile) {
        PermissionDecision::Allow => PermissionResponse::Allow,
        // Unentschiedene Anfragen werden abgelehnt; die Oberfläche fragt den Nutzer.
        PermissionDecision::Ask(_) | PermissionDecision::Deny => PermissionResponse::Deny,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PermissionDecision {
    Allow,
    Deny,
    /// Noch nicht entschieden: Name des Schalters, den die Oberfläche setzen darf.
    Ask(&'static str),
}

fn permission_decision(kind: PermissionKind, profile: &PageProfile) -> PermissionDecision {
    let settings = &profile.settings;
    let site = &profile.overrides;
    let (enabled, granted, key) = match kind {
        PermissionKind::Camera => (
            settings.camera_enabled,
            site.camera_enabled,
            "cameraEnabled",
        ),
        PermissionKind::Microphone => (
            settings.microphone_enabled,
            site.microphone_enabled,
            "microphoneEnabled",
        ),
        PermissionKind::Geolocation => (
            settings.location_enabled,
            site.location_enabled,
            "locationEnabled",
        ),
        PermissionKind::Notifications => (
            settings.notifications_enabled,
            site.notifications_enabled,
            "notificationsEnabled",
        ),
        PermissionKind::ClipboardRead => (
            settings.clipboard_enabled,
            site.clipboard_enabled,
            "clipboardEnabled",
        ),
        _ => return PermissionDecision::Deny,
    };
    match (enabled, granted) {
        (false, _) | (true, Some(false)) => PermissionDecision::Deny,
        (true, Some(true)) => PermissionDecision::Allow,
        (true, None) => PermissionDecision::Ask(key),
    }
}

/// Auch über dem Speicherlimit schläft ein gerade erst verlassener Tab nicht sofort ein.
const RAM_GRACE: Duration = Duration::from_secs(15);

/// Nach dieser Zeit ohne Nutzung schläft ein Hintergrund-Tab ein (Speicher frei).
const SLEEP_AFTER: Duration = Duration::from_secs(10 * 60);

struct AppState {
    /// Zuletzt gemessener Speicherverbrauch in MB (0 = unbekannt).
    memory_mb: AtomicU64,
    /// Verbrauch je Tab (nur Windows gefüllt).
    usage: Mutex<usage::Meter>,
    titles: Mutex<titles::Titles>,
    /// Blockierte Anfragen der geladenen Seite je Webview (nur Windows zählbar).
    blocked: Mutex<HashMap<String, u32>>,
    host: Mutex<Host>,
    /// Regeln für den Windows-Netzfilter. Eigene, nur kurz gehaltene Sperre: Der Filter
    /// fragt im Haupt-Thread und darf weder auf den Host warten noch ungeprüft durchlassen.
    filter: RwLock<RequestFilter>,
    pages: Mutex<Pages>,
    /// Name der Webview → noch nicht geladene erste Adresse. Nur kurz sperren.
    first_loads: Mutex<HashMap<String, FirstLoad>>,
    /// Sorgt dafür, dass immer nur ein Befehl samt Abgleich läuft.
    serial: Mutex<()>,
    /// Laufende Downloads: Adresse → Kennungen (Reihenfolge der Anfragen).
    pending_downloads: Mutex<HashMap<String, VecDeque<String>>>,
    download_guard: Mutex<DownloadGuard>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Merkt die erste Adresse einer neuen Webview vor und liefert deren Kennung.
fn expect_first_load(app: &AppHandle, label: &str, url: Url) -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let failed = false;
    let state = app.state::<AppState>();
    lock(&state.first_loads).insert(label.to_string(), FirstLoad { id, url, failed });
    id
}

/// Der Filter steht: aktuelle erste Adresse laden. Ohne `id` nur, wenn sie zuvor an einem
/// fehlgeschlagenen Filter hing. `true`, wenn die Webview noch auf ihre erste Adresse wartete.
fn start_first_load(app: &AppHandle, webview: &Webview, id: Option<u64>) -> bool {
    let state = app.state::<AppState>();
    let label = webview.label();
    let url = {
        let mut waiting = lock(&state.first_loads);
        let Some(first) = waiting.get(label) else {
            return false;
        };
        if id.map_or(!first.failed, |id| id != first.id) {
            return true;
        }
        waiting.remove(label).map(|first| first.url)
    };
    if let Some(url) = url {
        let _ = webview.navigate(url);
    }
    true
}

/// Strikt: Diese Webview bleibt leer, bis sich die Regeln ändern.
fn first_load_failed(app: &AppHandle, label: &str, id: u64) {
    let state = app.state::<AppState>();
    if let Some(first) = lock(&state.first_loads).get_mut(label)
        && first.id == id
    {
        first.failed = true;
    }
}

/// Navigiert eine Webview, aber nie an einem noch fehlenden Filter vorbei.
fn navigate_page(app: &AppHandle, webview: &Webview, url: Url) {
    let state = app.state::<AppState>();
    let mut waiting = lock(&state.first_loads);
    match waiting.get_mut(webview.label()) {
        Some(first) => first.url = url,
        // Unter der Sperre, damit eine gerade startende erste Adresse nicht danach kommt.
        None => {
            let _ = webview.navigate(url);
        }
    }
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
    if let Command::RevealDownload { id } = &command {
        let name = lock(&state.host).finished_download_name(id);
        if let (Some(name), Some(dir)) = (name, download_directory(app)) {
            reveal_in_file_manager(&dir, &name);
        }
    }
    if let Command::CancelDownload { id } = &command {
        transfers::cancel(app, id.clone());
    }
    if let Command::FillPassword { id } = &command {
        fill_password(app, id);
    }
    if let Command::FindInPage { text, backwards } = &command {
        find_in_page(app, text, *backwards);
    }
    if matches!(command, Command::ExportBookmarks) {
        return export_bookmarks(app);
    }
    if let Command::ExportSync { passphrase } = &command {
        return export_sync(app, passphrase);
    }
    if matches!(command, Command::ClearBrowsingData) {
        // Cookies, Cache und lokale Daten der Engine löschen (die Webviews teilen sich den Speicher).
        if let Some(webview) = app.get_webview(UI_LABEL) {
            let _ = webview.clear_all_browsing_data();
        }
    }
    if matches!(command, Command::ClearCache)
        && let Some(webview) = app.get_webview(UI_LABEL)
    {
        clear_cache(&webview);
    }
    let reload_tab = match &command {
        Command::Reload { tab_id } => Some(tab_id.clone()),
        _ => None,
    };

    if let Command::CloseTab { tab_id } = &command {
        remember_closed(app, tab_id);
    }

    if let Some((tab_id, url)) = loaded {
        lock(&state.pages).loaded.insert(tab_id, url);
    }

    let (response, snapshot) = {
        let mut host = lock(&state.host);
        let response = host.handle(command);
        // Vor dem Abgleich: Neu geladene Seiten sollen schon die neuen Regeln treffen.
        let filter = host.request_filter();
        *state
            .filter
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = filter;
        let snapshot = match host.handle(Command::GetState) {
            Response::State(snapshot) => Some(snapshot),
            _ => None,
        };
        (response, snapshot)
    };

    if let Some(snapshot) = snapshot {
        sync_pages(app, &snapshot);
        if let Some(webview) = reload_tab.and_then(|id| app.get_webview(&page_label(&id))) {
            let _ = webview.reload();
        }
        let mut snapshot = snapshot;
        mark_sleeping_tabs(app, &mut snapshot);
        let _ = app.emit_to(UI_LABEL, "host-state", &snapshot);
    }

    response
}

fn remember_closed(app: &AppHandle, tab_id: &str) {
    let state = app.state::<AppState>();
    let url = match lock(&state.host).handle(Command::GetState) {
        Response::State(snapshot) if !snapshot.private_mode => snapshot
            .tabs
            .into_iter()
            .find(|tab| tab.id == tab_id)
            .map(|tab| tab.url),
        _ => None,
    };
    if let Some(url) = url.filter(|url| is_web_url(url)) {
        let mut pages = lock(&state.pages);
        pages.closed.push(url);
        if pages.closed.len() > 20 {
            pages.closed.remove(0);
        }
    }
}

/// Führt ein Tastenkürzel aus (immer außerhalb des Tastatur-Rückrufs).
fn run_shortcut(app: &AppHandle, shortcut: Shortcut) {
    let app = app.clone();
    later(move || {
        let state = app.state::<AppState>();
        let response = lock(&state.host).handle(Command::GetState);
        let Response::State(snapshot) = response else {
            return;
        };
        let Some(index) = snapshot.tabs.iter().position(|tab| tab.is_active) else {
            return;
        };
        let tab = &snapshot.tabs[index];
        let tab_id = tab.id.clone();
        let count = snapshot.tabs.len();
        let tell_ui = |name: &str| {
            if let Some(ui) = app.get_webview(UI_LABEL) {
                let _ = ui.set_focus();
                let _ = app.emit_to(UI_LABEL, "shortcut", name);
            }
        };
        let command = match shortcut {
            Shortcut::NewTab => {
                apply(&app, Command::CreateTab { url: None });
                tell_ui("address");
                return;
            }
            Shortcut::ReopenTab => {
                let url = lock(&state.pages).closed.pop();
                url.map(|url| Command::CreateTab { url: Some(url) })
            }
            Shortcut::CloseTab => Some(Command::CloseTab { tab_id }),
            Shortcut::NextTab => Some(Command::ActivateTab {
                tab_id: snapshot.tabs[(index + 1) % count].id.clone(),
            }),
            Shortcut::PreviousTab => Some(Command::ActivateTab {
                tab_id: snapshot.tabs[(index + count - 1) % count].id.clone(),
            }),
            Shortcut::Reload => Some(Command::Reload { tab_id }),
            Shortcut::Back => Some(Command::GoBack { tab_id }),
            Shortcut::Forward => Some(Command::GoForward { tab_id }),
            Shortcut::Bookmark => Some(Command::ToggleBookmark { tab_id }),
            Shortcut::FocusAddress => return tell_ui("address"),
            Shortcut::Find => return tell_ui("find"),
            Shortcut::History => return tell_ui("history"),
            Shortcut::ZoomIn | Shortcut::ZoomOut | Shortcut::ZoomReset => {
                let mut pages = lock(&state.pages);
                let current = pages.zoom.get(&tab_id).copied().unwrap_or(1.0);
                let factor = shortcuts::zoom_step(current, shortcut);
                pages.zoom.insert(tab_id.clone(), factor);
                drop(pages);
                if let Some(webview) = app.get_webview(&page_label(&tab_id)) {
                    let _ = webview.set_zoom(factor);
                }
                return;
            }
        };
        if let Some(command) = command {
            apply(&app, command);
            focus_active(&app);
        }
    });
}

/// Gibt der sichtbaren Seite (sonst der Oberfläche) den Fokus, damit das nächste Kürzel
/// nicht in einer geschlossenen oder versteckten Webview landet.
fn focus_active(app: &AppHandle) {
    let state = app.state::<AppState>();
    let response = lock(&state.host).handle(Command::GetState);
    let Response::State(snapshot) = response else {
        return;
    };
    let page = snapshot
        .active_tab_id
        .and_then(|id| app.get_webview(&page_label(&id)));
    if let Some(webview) = page.or_else(|| app.get_webview(UI_LABEL)) {
        let _ = webview.set_focus();
    }
}

/// Hängt die Tastenkürzel an eine Webview (Oberfläche wie Webseite).
#[cfg(target_os = "linux")]
fn install_shortcuts(app: &AppHandle, webview: &Webview) {
    use gtk::prelude::WidgetExt;
    let app = app.clone();
    let _ = webview.with_webview(move |platform| {
        platform.inner().connect_key_press_event(move |_, event| {
            let state = event.state();
            let key = event.keyval().name().map(|name| name.to_lowercase());
            let shortcut = key.as_deref().and_then(|key| {
                let key = match key {
                    "iso_left_tab" => "tab",
                    "plus" | "kp_add" => "+",
                    "equal" => "=",
                    "minus" | "kp_subtract" => "-",
                    "kp_0" => "0",
                    other => other,
                };
                shortcuts::from_key(
                    state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
                    state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
                    state.contains(gtk::gdk::ModifierType::MOD1_MASK),
                    key,
                )
            });
            match shortcut {
                Some(shortcut) => {
                    run_shortcut(&app, shortcut);
                    gtk::glib::Propagation::Stop
                }
                None => gtk::glib::Propagation::Proceed,
            }
        });
    });
}

#[cfg(windows)]
fn install_shortcuts(app: &AppHandle, webview: &Webview) {
    let app = app.clone();
    let _ = webview.with_webview(move |platform| {
        let handler = move |ctrl, shift, alt, key: &str| {
            let shortcut = shortcuts::from_key(ctrl, shift, alt, key);
            if let Some(shortcut) = shortcut {
                run_shortcut(&app, shortcut);
            }
            shortcut.is_some()
        };
        if let Err(error) = webkit_filter::install_keys(&platform.controller(), handler) {
            eprintln!("Tastenkürzel nicht verfügbar: {error}");
        }
    });
}

/// Mittelklick oder Strg+Klick auf einen Link öffnet ihn in einem Hintergrund-Tab
/// (WebView2 macht das unter Windows selbst).
#[cfg(target_os = "linux")]
fn install_link_clicks(app: &AppHandle, webview: &Webview) {
    use gtk::prelude::WidgetExt;
    use webkit2gtk::{HitTestResultExt, WebViewExt};
    let app = app.clone();
    let _ = webview.with_webview(move |platform| {
        let hovered = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let target = hovered.clone();
        let view = platform.inner();
        view.connect_mouse_target_changed(move |_, hit, _| {
            *target.borrow_mut() = hit
                .context_is_link()
                .then(|| hit.link_uri().map(|uri| uri.to_string()))
                .flatten();
        });
        view.connect_button_press_event(move |_, event| {
            let ctrl = event.state().contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let wanted = event.button() == 2 || (event.button() == 1 && ctrl);
            let link = hovered.borrow().clone().filter(|url| is_web_url(url));
            match link {
                Some(url) if wanted => {
                    open_in_background(&app, url);
                    gtk::glib::Propagation::Stop
                }
                _ => gtk::glib::Propagation::Proceed,
            }
        });
    });
}

#[cfg(target_os = "linux")]
fn open_in_background(app: &AppHandle, url: String) {
    let app = app.clone();
    later(move || {
        let state = app.state::<AppState>();
        let response = lock(&state.host).handle(Command::GetState);
        let Response::State(before) = response else {
            return;
        };
        apply(&app, Command::CreateTab { url: Some(url) });
        if let Some(tab_id) = before.active_tab_id {
            apply(&app, Command::ActivateTab { tab_id });
        }
    });
}

/// macOS: die Oberfläche behandelt ihre eigenen Kürzel; auf Webseiten noch nicht.
#[cfg(not(any(target_os = "linux", windows)))]
fn install_shortcuts(_app: &AppHandle, _webview: &Webview) {}

/// Sucht `text` auf der aktiven Seite (markiert den nächsten Treffer).
fn find_in_page(app: &AppHandle, text: &str, backwards: bool) {
    let state = app.state::<AppState>();
    let response = lock(&state.host).handle(Command::GetState);
    let Response::State(snapshot) = response else {
        return;
    };
    let Some(webview) = snapshot
        .active_tab_id
        .and_then(|id| app.get_webview(&page_label(&id)))
    else {
        return;
    };
    if let Ok(needle) = serde_json::to_string(text) {
        let _ = webview.eval(format!("window.find({needle}, false, {backwards}, true)"));
    }
}

/// Trägt einen Eintrag in die aktive Seite ein. Maßgeblich ist die Adresse der Webview, nicht
/// die der Liste; das Skript prüft die Herkunft noch einmal selbst.
fn fill_password(app: &AppHandle, id: &str) {
    let state = app.state::<AppState>();
    let response = lock(&state.host).handle(Command::GetState);
    let Response::State(snapshot) = response else {
        return;
    };
    let Some(webview) = snapshot
        .active_tab_id
        .and_then(|tab| app.get_webview(&page_label(&tab)))
    else {
        return;
    };
    let Ok(page) = webview.url() else {
        return;
    };
    let Some((origin, username, password)) = lock(&state.host).credentials_for(id, &page) else {
        return;
    };
    if let Ok(arguments) = serde_json::to_string(&[origin, username, password]) {
        let _ = webview.eval(format!(
            "({}).apply(null, {arguments});",
            include_str!("fill.js").trim_end().trim_end_matches(';')
        ));
    }
}

fn mark_sleeping_tabs(app: &AppHandle, snapshot: &mut StateDto) {
    let state = app.state::<AppState>();
    let pages = lock(&state.pages);
    let meter = lock(&state.usage);
    for tab in &mut snapshot.tabs {
        tab.is_sleeping = pages.sleeping.contains(&tab.id);
        if let Some(usage) = meter
            .current
            .get(&tab.id)
            .filter(|_| pages.loaded.contains_key(&tab.id))
        {
            tab.heap_mb = Some(usage.heap_mb);
            tab.cpu_percent = Some(usage.cpu_percent);
        }
    }
    drop(meter);
    snapshot.memory_mb = Some(state.memory_mb.load(Ordering::Relaxed)).filter(|mb| *mb > 0);
    // Nur der Windows-Filter sieht jede Anfrage; WebKit meldet seine Sperren nicht.
    snapshot.page_blocked = snapshot
        .active_tab_id
        .as_ref()
        .filter(|_| cfg!(windows) && snapshot.active_host.is_some())
        .map(|id| {
            let blocked = lock(&state.blocked);
            blocked.get(&page_label(id)).copied().unwrap_or(0)
        });
}

/// Webview-Callbacks laufen auf dem Haupt-Thread. Befehle daraus dürfen dort nicht laufen
/// (Deadlock beim Erzeugen von Webviews). Ein einzelner Arbeits-Thread führt sie in der
/// Reihenfolge ihres Eintreffens aus, damit „Seite gewechselt“ nie nach „fertig geladen“ kommt.
type Job = Box<dyn FnOnce() + Send>;

fn later(job: impl FnOnce() + Send + 'static) {
    static QUEUE: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<Job>();
        thread::spawn(move || {
            for job in receiver {
                job();
            }
        });
        sender
    });
    let _ = queue.send(Box::new(job));
}

fn apply_later(app: &AppHandle, command: Command) {
    let app = app.clone();
    later(move || {
        apply(&app, command);
    });
}

fn title_changed(app: &AppHandle, tab_id: &str, title: String) {
    let show = |app: &AppHandle, tab_id: &str, title: String| {
        apply_later(
            app,
            Command::FinishLoading {
                tab_id: tab_id.to_string(),
                title,
                success: true,
            },
        );
    };
    let next = lock(&app.state::<AppState>().titles).changed(tab_id, title, Instant::now());
    match next {
        titles::Next::Now(title) => show(app, tab_id, title),
        titles::Next::Waiting => {}
        titles::Next::After(pause) => {
            let (app, tab_id) = (app.clone(), tab_id.to_string());
            thread::spawn(move || {
                thread::sleep(pause);
                let title = lock(&app.state::<AppState>().titles).take(&tab_id, Instant::now());
                if let Some(title) = title {
                    show(&app, &tab_id, title);
                }
            });
        }
    }
}

/// Übernimmt die Adresse, die die Hauptseite tatsächlich geladen hat (nie die eines Rahmens).
fn page_committed(app: &AppHandle, tab_id: String, url: String) {
    let app = app.clone();
    later(move || {
        if current_tab_url(&app, &tab_id).is_some_and(|current| current != url) {
            apply_with(
                &app,
                Command::Navigate {
                    tab_id: tab_id.clone(),
                    input: url.clone(),
                },
                Some((tab_id, url)),
            );
        }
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

/// Entscheidet, ob eine Webview zu `url` navigieren darf. Die Engine meldet hier auch
/// Navigationen von Rahmen (iframes); die Adressleiste folgt deshalb erst [`page_committed`].
fn allow_navigation(app: &AppHandle, tab_id: &str, profile: &PageProfile, url: &Url) -> bool {
    // Nur Webadressen: kein file:, data:, javascript:, tauri: usw.
    if !matches!(url.scheme(), "http" | "https") {
        return url.as_str() == "about:blank";
    }

    // Tracking entfernen und HTTP auf HTTPS anheben. Bei einer Änderung wird die
    // ursprüngliche Navigation abgebrochen und die bereinigte gestartet.
    let clean = upgrade_to_https(&strip_tracking_params(url));
    if clean != *url {
        restart_navigation(app, tab_id, url, clean, false);
        return false;
    }

    // Website mit eigenen Ausnahmen: erst die passende Webview bauen, dann laden.
    let target = page_profile(app, url.as_str());
    if target.overrides != SitePrivacyOverrides::default() && target != *profile {
        restart_navigation(app, tab_id, url, clean, true);
        return false;
    }

    true
}

/// Lädt nach einer abgebrochenen Navigation die Hauptseite neu – aber nur, wenn die Adresse
/// nicht von einem Rahmen der Seite stammt (der bleibt dann leer).
fn restart_navigation(app: &AppHandle, tab_id: &str, from: &Url, to: Url, through_host: bool) {
    let app = app.clone();
    let tab_id = tab_id.to_string();
    let from = serde_json::to_string(from.as_str()).unwrap_or_default();
    thread::spawn(move || {
        let Some(webview) = app.get_webview(&page_label(&tab_id)) else {
            return;
        };
        let script = format!(
            "Array.from(document.querySelectorAll('iframe,frame'), f => f.src).includes({from})"
        );
        let (sender, receiver) = mpsc::channel();
        let asked = webview.eval_with_callback(script, move |result| {
            let _ = sender.send(result);
        });
        // Im Zweifel nicht navigieren: lieber ein Klick ohne Wirkung als ein Rahmen, der
        // die ganze Seite ersetzt.
        if asked.is_err()
            || receiver
                .recv_timeout(Duration::from_secs(1))
                .map_or(true, |result| result != "false")
        {
            return;
        }
        if through_host {
            later(move || {
                apply(
                    &app,
                    Command::Navigate {
                        tab_id,
                        input: to.to_string(),
                    },
                );
            });
        } else {
            let _ = webview.navigate(to);
        }
    });
}

fn create_page(
    app: &AppHandle,
    window: &Window,
    tab: &TabDto,
    bounds: Bounds,
    rules: Option<PageRules>,
    profile: PageProfile,
    private_mode: bool,
) {
    let Ok(url) = tab.url.parse::<Url>() else {
        return;
    };

    let permission_app = app.clone();
    let nav_app = app.clone();
    let nav_tab = tab.id.clone();
    let load_app = app.clone();
    let load_tab = tab.id.clone();
    let title_app = app.clone();
    let title_tab = tab.id.clone();
    let window_app = app.clone();
    let download_app = app.clone();

    // Linux lädt grundsätzlich erst nach Filterinstallation. Im strikten Modus bleibt
    // die Seite auch auf Plattformen ohne nativen Filter leer, statt ungeschützt zu starten.
    let fail_closed = lock(&app.state::<AppState>().host).shields_fail_closed_for(&url);
    let defer_load = cfg!(any(target_os = "linux", windows)) || fail_closed;
    let initial = if defer_load {
        Url::parse("about:blank").expect("gültige URL")
    } else {
        url.clone()
    };

    let builder = WebviewBuilder::new(page_label(&tab.id), WebviewUrl::External(initial))
        .incognito(private_mode)
        // Geräte- und Standortzugriff nur nach den Datenschutz-Schaltern.
        // Maßgeblich ist die Website, die gerade wirklich angezeigt wird.
        .on_permission_request(move |webview, kind| {
            let url = webview.url().map(|url| url.to_string()).unwrap_or_default();
            let profile = page_profile(&permission_app, &url);
            if let PermissionDecision::Ask(key) = permission_decision(kind, &profile) {
                if let Ok(parsed) = url.parse::<Url>() {
                    if matches!(parsed.scheme(), "http" | "https") {
                        let _ = permission_app.emit_to(
                            UI_LABEL,
                            "permission-request",
                            serde_json::json!({ "origin": parsed.origin().ascii_serialization(), "key": key }),
                        );
                    }
                }
            }
            permission_response(kind, &profile)
        })
        .on_navigation({
            let profile = profile.clone();
            move |url| allow_navigation(&nav_app, &nav_tab, &profile, url)
        })
        .on_page_load(move |webview, payload| {
            if payload.url().scheme() == "about" {
                return;
            }
            if matches!(payload.event(), PageLoadEvent::Started) {
                let state = load_app.state::<AppState>();
                lock(&state.blocked).remove(webview.label());
                lock(&state.titles).forget(&load_tab);
                page_committed(&load_app, load_tab.clone(), payload.url().to_string());
            } else {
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
            title_changed(&title_app, &title_tab, title);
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

    // Downloads: nur Webadressen, bereinigter Dateiname, nie überschreiben, nie automatisch öffnen.
    let mut builder =
        builder.on_download(move |webview, event| handle_download(&download_app, &webview, event));
    let script = profile.settings.page_script();
    if !script.is_empty() {
        builder = builder.initialization_script_for_all_frames(script);
    }
    // Linux sperrt nur die Skripte der Seite (siehe `apply_engine_settings`), damit der Browser
    // selbst noch prüfen kann, ob eine Navigation aus einem Rahmen kam.
    if !profile.settings.javascript_enabled && !cfg!(target_os = "linux") {
        builder = builder.disable_javascript();
    }
    if profile.settings.clipboard_enabled {
        builder = builder.enable_clipboard_access();
    }

    match window.add_child(
        builder,
        LogicalPosition::new(bounds.x, bounds.y),
        LogicalSize::new(bounds.width, bounds.height),
    ) {
        Ok(webview) => {
            apply_engine_settings(&webview, &profile.settings);
            install_shortcuts(app, &webview);
            transfers::watch(app, &webview);
            #[cfg(target_os = "linux")]
            install_link_clicks(app, &webview);
            let first = defer_load.then(|| expect_first_load(app, webview.label(), url));
            install_shields(app, &webview, rules, first, fail_closed);
        }
        Err(error) => eprintln!(
            "Webview für Tab {} konnte nicht erzeugt werden: {error}",
            tab.id
        ),
    }
}

fn place(webview: &Webview, bounds: Bounds) {
    let _ = webview.set_position(LogicalPosition::new(bounds.x, bounds.y));
    let _ = webview.set_size(LogicalSize::new(bounds.width, bounds.height));
}

/// Kennung und Startadresse einer Seite der Seitenleiste.
fn side_page(panel: SidePanelDto) -> (&'static str, &'static str) {
    match panel {
        SidePanelDto::Twitch => ("side-twitch", "https://www.twitch.tv/"),
        SidePanelDto::Discord => ("side-discord", "https://discord.com/app"),
        SidePanelDto::Whatsapp => ("side-whatsapp", "https://web.whatsapp.com/"),
    }
}

/// Seitenleiste: gleicher Schutz wie Tabs (Shields, Berechtigungen, keine IPC), eigene Fläche.
fn sync_side_panel(app: &AppHandle, window: &Window, pages: &mut Pages, snapshot: &StateDto) {
    let open = snapshot.side_panel.map(side_page);
    for id in &pages.side_loaded {
        if open.is_none_or(|(wanted, _)| wanted != *id)
            && let Some(webview) = app.get_webview(&page_label(id))
        {
            let _ = webview.hide();
        }
    }
    let (Some((id, url)), Some(bounds)) = (open, pages.side_bounds) else {
        return;
    };
    let name = page_label(id);
    if !pages.side_loaded.contains(id) {
        let tab = TabDto {
            id: id.to_string(),
            title: String::new(),
            url: url.to_string(),
            is_active: false,
            is_pinned: true,
            is_muted: false,
            is_sleeping: false,
            can_go_back: false,
            can_go_forward: false,
            is_loading: false,
            heap_mb: None,
            cpu_percent: None,
        };
        create_page(
            app,
            window,
            &tab,
            bounds,
            shield_rules(app, url),
            page_profile(app, url),
            snapshot.private_mode,
        );
        pages.side_loaded.insert(id);
        pages.limits.remove(id);
    }
    let Some(webview) = app.get_webview(&name) else {
        return;
    };
    let limits = (snapshot.cpu_limit_percent, snapshot.network_limit_mbit);
    if pages.limits.get(id).copied().unwrap_or_default() != limits {
        set_page_limits(&webview, limits);
        pages.limits.insert(id.to_string(), limits);
    }
    place(&webview, bounds);
    let _ = webview.show();
}

/// Gleicht die nativen Webseiten-Webviews mit dem Zustand des Hosts ab.
fn sync_pages(app: &AppHandle, snapshot: &StateDto) {
    let Some(window) = app.get_window(MAIN_WINDOW) else {
        return;
    };

    let state = app.state::<AppState>();
    let mut pages = lock(&state.pages);

    // Beim Wechsel des Privatmodus werden alle Seiten neu aufgebaut: Cookies, Cache und
    // Verlauf der Engine dürfen nicht zwischen privatem und normalem Surfen wechseln.
    if pages.private_mode != snapshot.private_mode {
        for id in pages.loaded.keys() {
            if let Some(webview) = app.get_webview(&page_label(id)) {
                let _ = webview.close();
            }
        }
        pages.loaded.clear();
        pages.filters.clear();
        pages.profiles.clear();
        pages.muted.clear();
        pages.sleeping.clear();
        for id in pages.side_loaded.drain() {
            if let Some(webview) = app.get_webview(&page_label(id)) {
                let _ = webview.close();
            }
        }
        pages.private_mode = snapshot.private_mode;
    }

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
        pages.filters.remove(&id);
        pages.profiles.remove(&id);
        pages.muted.remove(&id);
        pages.last_active.remove(&id);
        pages.sleeping.remove(&id);
        pages.zoom.remove(&id);
        lock(&state.titles).forget(&id);
        lock(&state.first_loads).remove(&page_label(&id));
    }

    sync_side_panel(app, &window, &mut pages, snapshot);

    let bounds = pages.bounds;

    for tab in &snapshot.tabs {
        let name = page_label(&tab.id);

        if !is_web_url(&tab.url) {
            // Startseite oder interne Seite: keine Webseite anzeigen.
            pages.filters.remove(&tab.id);
            pages.muted.remove(&tab.id);
            pages.sleeping.remove(&tab.id);
            if pages.loaded.remove(&tab.id).is_some() {
                if let Some(webview) = app.get_webview(&name) {
                    let _ = webview.close();
                }
            }
            continue;
        }

        if tab.is_active {
            pages.sleeping.remove(&tab.id);
            pages.last_active.insert(tab.id.clone(), Instant::now());
        } else {
            pages
                .last_active
                .entry(tab.id.clone())
                .or_insert_with(Instant::now);
            if pages.sleeping.contains(&tab.id) {
                continue; // schläft: keine Webview, bis der Tab wieder aktiv wird
            }
        }

        // Geänderte Schalter (oder eine andere Website mit Ausnahmen): Seite neu aufbauen.
        let profile = page_profile(app, &tab.url);
        if pages.loaded.contains_key(&tab.id) && pages.profiles.get(&tab.id) != Some(&profile) {
            if let Some(webview) = app.get_webview(&name) {
                let _ = webview.close();
            }
            pages.loaded.remove(&tab.id);
            pages.filters.remove(&tab.id);
        }

        match pages.loaded.get(&tab.id).cloned() {
            None => {
                pages.muted.insert(tab.id.clone(), false);
                pages.limits.remove(&tab.id);
                let rules = shield_rules(app, &tab.url);
                pages.filters.insert(tab.id.clone(), rules_id(&rules));
                create_page(
                    app,
                    &window,
                    tab,
                    bounds.unwrap_or_default(),
                    rules,
                    profile.clone(),
                    snapshot.private_mode,
                );
                if let Some(factor) = pages.zoom.get(&tab.id)
                    && let Some(webview) = app.get_webview(&name)
                {
                    let _ = webview.set_zoom(*factor);
                }
                pages.loaded.insert(tab.id.clone(), tab.url.clone());
                pages.profiles.insert(tab.id.clone(), profile);
            }
            Some(last) if last != tab.url => {
                if let (Some(webview), Ok(url)) = (app.get_webview(&name), tab.url.parse::<Url>()) {
                    navigate_page(app, &webview, url);
                }
                pages.loaded.insert(tab.id.clone(), tab.url.clone());
            }
            Some(_) => {}
        }

        // Shields-Regeln können sich durch Stufe, Seiten-Schalter oder Navigation ändern.
        let rules = shield_rules(app, &tab.url);
        let wanted = rules_id(&rules);
        if pages.filters.get(&tab.id) != Some(&wanted) {
            if let Some(webview) = app.get_webview(&name) {
                let fail_closed = Url::parse(&tab.url).is_ok_and(|url| {
                    lock(&app.state::<AppState>().host).shields_fail_closed_for(&url)
                });
                install_shields(app, &webview, rules, None, fail_closed);
            }
            pages.filters.insert(tab.id.clone(), wanted);
        }

        if pages.muted.get(&tab.id).copied().unwrap_or(false) != tab.is_muted {
            if let Some(webview) = app.get_webview(&name) {
                set_page_muted(&webview, tab.is_muted);
                pages.muted.insert(tab.id.clone(), tab.is_muted);
            }
        }

        let limits = (snapshot.cpu_limit_percent, snapshot.network_limit_mbit);
        // Ohne je gesetztes Limit wird die Webview gar nicht angefasst.
        if pages.limits.get(&tab.id).copied().unwrap_or_default() != limits
            && let Some(webview) = app.get_webview(&name)
        {
            set_page_limits(&webview, limits);
            pages.limits.insert(tab.id.clone(), limits);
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

/// Schaltet den Ton einer Seiten-Webview stumm (Linux und Windows; macOS noch wirkungslos).
#[cfg(target_os = "linux")]
fn set_page_muted(webview: &Webview, muted: bool) {
    use webkit2gtk::WebViewExt;
    let _ = webview.with_webview(move |platform| {
        let view = platform.inner();
        view.set_is_muted(muted);
        if cfg!(debug_assertions) {
            eprintln!(
                "Tab stumm: gewünscht {muted}, WebKit meldet {}",
                view.is_muted()
            );
        }
    });
}

#[cfg(windows)]
fn set_page_muted(webview: &Webview, muted: bool) {
    let _ = webview.with_webview(move |platform| {
        if let Err(error) = webkit_filter::set_muted(&platform.controller(), muted) {
            eprintln!("Stummschalten fehlgeschlagen: {error}");
        }
    });
}

#[cfg(not(any(target_os = "linux", windows)))]
fn set_page_muted(_webview: &Webview, _muted: bool) {}

/// CPU- und Netzwerk-Limiter (nur Windows; die Oberfläche sperrt sie anderswo).
#[cfg(windows)]
fn set_page_limits(webview: &Webview, (cpu, mbit): (Option<u8>, Option<u32>)) {
    let _ = webview.with_webview(move |platform| {
        if let Err(error) = webkit_filter::set_limits(&platform.controller(), cpu, mbit) {
            eprintln!("Limiter fehlgeschlagen: {error}");
        }
    });
}

#[cfg(not(windows))]
fn set_page_limits(_webview: &Webview, _limits: (Option<u8>, Option<u32>)) {}

#[cfg(windows)]
fn clear_cache(webview: &Webview) {
    let _ = webview.with_webview(move |platform| {
        if let Err(error) = webkit_filter::clear_cache(&platform.controller()) {
            eprintln!("Zwischenspeicher nicht geleert: {error}");
        }
    });
}

#[cfg(target_os = "linux")]
fn clear_cache(webview: &Webview) {
    use webkit2gtk::{WebContextExt, WebViewExt};
    let _ = webview.with_webview(|platform| {
        if let Some(context) = platform.inner().context() {
            context.clear_cache();
        }
    });
}

/// macOS: nur „alles löschen“ vorhanden (siehe Oberfläche).
#[cfg(not(any(target_os = "linux", windows)))]
fn clear_cache(_webview: &Webview) {}

/// Spielt die Seite gerade Ton ab? Im Zweifel `true`, damit nie ein laufender Tab einschläft.
#[cfg(target_os = "linux")]
fn page_plays_audio(webview: &Webview) -> bool {
    use webkit2gtk::WebViewExt;
    let (sender, receiver) = mpsc::channel();
    if webview
        .with_webview(move |platform| {
            let _ = sender.send(platform.inner().is_playing_audio());
        })
        .is_err()
    {
        return true;
    }
    receiver
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or(true)
}

#[cfg(windows)]
fn page_plays_audio(webview: &Webview) -> bool {
    let (sender, receiver) = mpsc::channel();
    if webview
        .with_webview(move |platform| {
            let playing = webkit_filter::is_playing_audio(&platform.controller());
            let _ = sender.send(playing.unwrap_or(true));
        })
        .is_err()
    {
        return true;
    }
    receiver
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or(true)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn page_plays_audio(_webview: &Webview) -> bool {
    true
}

/// Entscheidet, ob ein Tab einschlafen darf.
fn should_sleep(
    idle: Duration,
    limit: Duration,
    is_active: bool,
    is_pinned: bool,
    plays_audio: bool,
    is_game_tab: bool,
) -> bool {
    !is_active && !is_pinned && !plays_audio && !is_game_tab && idle >= limit
}

/// Fragt jede geladene Seite nach ihrem Verbrauch; die Antworten kommen nachträglich
/// im Hauptthread an und erscheinen mit dem nächsten Zustand in der Oberfläche.
#[cfg(windows)]
fn measure_tabs(app: &AppHandle) {
    let state = app.state::<AppState>();
    let ids: HashSet<String> = lock(&state.pages).loaded.keys().cloned().collect();
    lock(&state.usage).retain(|id| ids.contains(id));
    for id in ids {
        let Some(webview) = app.get_webview(&page_label(&id)) else {
            continue;
        };
        let app = app.clone();
        let _ = webview.with_webview(move |platform| {
            let done = move |json: String| {
                let state = app.state::<AppState>();
                lock(&state.usage).record(&id, &json, Instant::now());
            };
            if let Err(error) = webkit_filter::page_metrics(&platform.controller(), done) {
                eprintln!("Messung fehlgeschlagen: {error}");
            }
        });
    }
}

#[cfg(not(windows))]
fn measure_tabs(_app: &AppHandle) {}

/// Schaltet lange ungenutzte Hintergrund-Tabs in den Schlaf (Webview schließen, Adresse behalten).
fn sleep_idle_tabs(app: &AppHandle, limit: Duration) {
    let state = app.state::<AppState>();
    measure_tabs(app);
    let _serial = lock(&state.serial);
    let memory = memory::used_mb();
    state
        .memory_mb
        .store(memory.unwrap_or(0), Ordering::Relaxed);
    let mut ram_limit = None;
    let (active, pinned, game_tabs): (Option<String>, HashSet<String>, HashSet<String>) =
        match lock(&state.host).handle(Command::GetState) {
            Response::State(snapshot) => {
                ram_limit = snapshot.ram_limit_mb;
                let pinned = snapshot
                    .tabs
                    .iter()
                    .filter(|tab| tab.is_pinned)
                    .map(|tab| tab.id.clone())
                    .collect();
                let game_tabs = snapshot
                    .tabs
                    .iter()
                    .filter(|tab| {
                        Url::parse(&tab.url)
                            .ok()
                            .is_some_and(|url| game_engine::is_game_site(&url))
                    })
                    .map(|tab| tab.id.clone())
                    .collect();
                (snapshot.active_tab_id, pinned, game_tabs)
            }
            _ => (None, HashSet::new(), HashSet::new()),
        };
    // Debug-Builds: Limit zum Testen überschreiben.
    if cfg!(debug_assertions)
        && let Some(mb) = std::env::var("ANDROMEDA_RAM_MB")
            .ok()
            .and_then(|value| value.parse().ok())
    {
        ram_limit = Some(mb);
    }
    let over_limit = matches!((memory, ram_limit), (Some(used), Some(max)) if used > max);
    let candidates: Vec<String> = {
        let pages = lock(&state.pages);
        let mut idle_tabs: Vec<(&String, Duration)> = pages
            .loaded
            .keys()
            .filter(|id| !pages.sleeping.contains(*id))
            .map(|id| {
                let idle = pages
                    .last_active
                    .get(id)
                    .map_or(Duration::ZERO, Instant::elapsed);
                (id, idle)
            })
            .collect();
        // Am längsten ungenutzte zuerst.
        idle_tabs.sort_by_key(|(_, idle)| std::cmp::Reverse(*idle));
        let allowed = |id: &str, idle, limit| {
            should_sleep(
                idle,
                limit,
                active.as_deref() == Some(id),
                pinned.contains(id),
                false,
                game_tabs.contains(id),
            )
        };
        let mut ids: Vec<String> = idle_tabs
            .iter()
            .filter(|(id, idle)| allowed(id, *idle, limit))
            .map(|(id, _)| (*id).clone())
            .collect();
        // Über dem Speicherlimit: je Durchlauf ein weiterer Tab, dann wird neu gemessen.
        if over_limit
            && ids.is_empty()
            && let Some((id, _)) = idle_tabs
                .iter()
                .find(|(id, idle)| allowed(id, *idle, RAM_GRACE))
        {
            ids.push((*id).clone());
        }
        ids
    };
    for id in candidates {
        let Some(webview) = app.get_webview(&page_label(&id)) else {
            continue;
        };
        if page_plays_audio(&webview) {
            continue;
        }
        let _ = webview.close();
        if cfg!(debug_assertions) {
            eprintln!("Tab {id} schläft jetzt");
        }
        let mut pages = lock(&state.pages);
        pages.loaded.remove(&id);
        pages.filters.remove(&id);
        pages.muted.remove(&id);
        pages.sleeping.insert(id);
    }
    let mut snapshot = match lock(&state.host).handle(Command::GetState) {
        Response::State(snapshot) => snapshot,
        _ => return,
    };
    mark_sleeping_tabs(app, &mut snapshot);
    let _ = app.emit_to(UI_LABEL, "host-state", &snapshot);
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
    side: Option<bool>,
) -> Result<(), String> {
    let valid = [x, y, width, height].iter().all(|value| value.is_finite())
        && x >= 0.0
        && y >= 0.0
        && (1.0..=MAX_VIEWPORT).contains(&width)
        && (1.0..=MAX_VIEWPORT).contains(&height);

    if !valid {
        return Err("Ungültige Maße für die Seitenfläche".to_string());
    }

    let bounds = Bounds {
        x,
        y,
        width,
        height,
    };
    {
        let state = app.state::<AppState>();
        let mut pages = lock(&state.pages);
        if side == Some(true) {
            pages.side_bounds = Some(bounds);
        } else {
            pages.bounds = Some(bounds);
        }
    }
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

            // Schlüssel für die lokalen Dateien. Fehlt er, startet der Browser lieber
            // ohne Sitzung/Verlauf zu schreiben als im Klartext (None = Klartext nur in Tests).
            let key = app
                .path()
                .app_data_dir()
                .ok()
                .and_then(|dir| secure_store::default_key(&dir).ok());
            let session_path = key.as_ref().and(session_path);

            let host = Host::with_key(session_path, Edition::Free, key);
            app.manage(AppState {
                filter: RwLock::new(host.request_filter()),
                pending_downloads: Mutex::new(HashMap::new()),
                memory_mb: AtomicU64::new(0),
                usage: Mutex::new(usage::Meter::default()),
                titles: Mutex::new(titles::Titles::default()),
                blocked: Mutex::new(HashMap::new()),
                host: Mutex::new(host),
                pages: Mutex::new(Pages::default()),
                first_loads: Mutex::new(HashMap::new()),
                download_guard: Mutex::new(DownloadGuard::default()),
                serial: Mutex::new(()),
            });
            updates::start(app.handle());

            // Hintergrund-Tabs schlafen lassen (Debug-Builds: Zeit per Umgebungsvariable testbar).
            let sleep_limit = if cfg!(debug_assertions) {
                std::env::var("ANDROMEDA_SLEEP_SECS")
                    .ok()
                    .and_then(|value| value.parse().ok())
                    .map_or(SLEEP_AFTER, Duration::from_secs)
            } else {
                SLEEP_AFTER
            };
            let sleeper = app.handle().clone();
            thread::spawn(move || {
                loop {
                    thread::sleep(Duration::from_secs(5).min(sleep_limit));
                    sleep_idle_tabs(&sleeper, sleep_limit);
                }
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

            // Wichtig: wry erlaubt standardmäßig JEDEN Download. Unter Linux entscheidet der
            // zuerst registrierte Handler des gemeinsamen WebContext für alle Webviews – das ist
            // die UI-Webview. Deshalb gelten die Download-Regeln hier und auf den Seiten-Webviews
            // (die z. B. im Privatmodus einen eigenen Kontext haben).
            let ui_app = app.handle().clone();
            let ui = window.add_child(
                WebviewBuilder::new(UI_LABEL, WebviewUrl::App("index.html".into()))
                    .auto_resize()
                    .on_download(move |webview, event| handle_download(&ui_app, &webview, event)),
                LogicalPosition::new(0.0, 0.0),
                size,
            )?;
            install_shortcuts(app.handle(), &ui);

            #[cfg(debug_assertions)]
            testkit::start(app.handle());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Andromeda konnte nicht gestartet werden");
}

/// Regeln für die Seite `tab_url` laut aktuellem Shields-Zustand des Hosts.
fn shield_rules(app: &AppHandle, tab_url: &str) -> Option<PageRules> {
    let url = Url::parse(tab_url).ok()?;
    let state = app.state::<AppState>();
    lock(&state.host).webkit_rules(&url)
}

/// Engine-Einstellungen, die WebKitGTK direkt kennt. Andere Plattformen nutzen nur das
/// Seitenskript und die Berechtigungsabfrage.
#[cfg(target_os = "linux")]
fn apply_engine_settings(webview: &Webview, settings: &PrivacySettings) {
    use webkit2gtk::{
        CookieAcceptPolicy, CookieManagerExt, SettingsExt, WebContextExt, WebViewExt,
    };
    let settings = settings.clone();
    let _ = webview.with_webview(move |platform| {
        let view = platform.inner();
        if let Some(engine) = WebViewExt::settings(&view) {
            engine.set_enable_javascript_markup(settings.javascript_enabled);
            engine.set_auto_load_images(settings.images_enabled);
            engine.set_javascript_can_open_windows_automatically(settings.popups_enabled);
            engine.set_media_playback_requires_user_gesture(!settings.autoplay_enabled);
            engine.set_javascript_can_access_clipboard(settings.clipboard_enabled);
            engine.set_enable_media_stream(settings.camera_enabled || settings.microphone_enabled);
        }
        if let Some(cookies) = view.context().and_then(|context| context.cookie_manager()) {
            cookies.set_accept_policy(if settings.third_party_cookies_enabled {
                CookieAcceptPolicy::Always
            } else {
                CookieAcceptPolicy::NoThirdParty
            });
        }
    });
}

#[cfg(not(target_os = "linux"))]
fn apply_engine_settings(_webview: &Webview, _settings: &PrivacySettings) {}

fn rules_id(rules: &Option<PageRules>) -> String {
    rules.as_ref().map(|(id, _)| id.clone()).unwrap_or_default()
}

/// Setzt den Content-Blocker einer Seiten-Webview. `first` ist die Kennung einer neuen
/// Webview, die danach ihre erste Adresse lädt; sonst wird die laufende Seite neu geladen.
#[cfg(target_os = "linux")]
fn install_shields(
    app: &AppHandle,
    webview: &Webview,
    rules: Option<PageRules>,
    first: Option<u64>,
    fail_closed: bool,
) {
    let store_dir = app
        .path()
        .app_data_dir()
        .map(|dir| dir.join("shield-filters"))
        .unwrap_or_else(|_| std::env::temp_dir().join("andromeda-shield-filters"));
    let finish = {
        let (app, webview) = (app.clone(), webview.clone());
        move |ok: bool| {
            if !ok {
                eprintln!(
                    "Shields: Filter fehlgeschlagen ({})",
                    if fail_closed {
                        "Seite bleibt leer"
                    } else {
                        "Seite ungefiltert"
                    }
                );
                if fail_closed {
                    // Strikt: nicht ungefiltert laden; die Seite bleibt leer.
                    if let Some(id) = first {
                        first_load_failed(&app, webview.label(), id);
                    }
                    let _ = webview.navigate(blank_url());
                    return;
                }
            }
            if !start_first_load(&app, &webview, first) && first.is_none() {
                let _ = webview.reload();
            }
        }
    };
    let done = finish.clone();
    if let Err(error) = webview.with_webview(move |platform| {
        webkit_filter::apply(&platform.inner(), &store_dir, rules, done);
    }) {
        eprintln!("Shields konnten nicht installiert werden: {error}");
        // Auch ein Fehler beim Zugriff auf die native Webview darf Strikt nicht umgehen.
        finish(false);
    }
}

/// Windows: Filter einmal je Webview anhängen; er fragt bei jeder Anfrage den aktuellen Stand
/// der Regeln ab, deshalb genügt bei geänderten Regeln ein Neuladen.
#[cfg(windows)]
fn install_shields(
    app: &AppHandle,
    webview: &Webview,
    _rules: Option<PageRules>,
    first: Option<u64>,
    fail_closed: bool,
) {
    let Some(id) = first else {
        let waiting = if fail_closed {
            lock(&app.state::<AppState>().first_loads).contains_key(webview.label())
        } else {
            start_first_load(app, webview, None)
        };
        if !waiting {
            let _ = webview.reload();
        }
        return;
    };
    let filter_app = app.clone();
    let label = webview.label().to_string();
    // Vor `with_webview` lesen: im Hauptthread darf der Host nicht gesperrt werden.
    let block_cookies = {
        let state = app.state::<AppState>();
        let url = lock(&state.first_loads)
            .get(&label)
            .map(|first| first.url.to_string());
        url.is_some_and(|url| !page_profile(app, &url).settings.third_party_cookies_enabled)
    };
    // `true` = Schutz steht. Außerhalb des WebView2-Rückrufs navigieren.
    let finish = {
        let (app, webview) = (app.clone(), webview.clone());
        move |protected: bool| {
            if !protected && fail_closed {
                first_load_failed(&app, webview.label(), id);
                return;
            }
            let (app, webview) = (app.clone(), webview.clone());
            thread::spawn(move || {
                start_first_load(&app, &webview, Some(id));
            });
        }
    };
    let done = finish.clone();
    let result = webview.with_webview(move |platform| {
        let block = move |request: &webkit_filter::Request| {
            let Ok(url) = Url::parse(&request.url) else {
                return false;
            };
            let page = Url::parse(&request.page).ok();
            let state = filter_app.state::<AppState>();
            let blocks = state
                .filter
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .blocks(
                    page.as_ref(),
                    &url,
                    request.kind == webkit_filter::RequestKind::Image,
                    request.kind == webkit_filter::RequestKind::Script,
                );
            if blocks {
                let mut blocked = lock(&state.blocked);
                let count = blocked.entry(label.clone()).or_default();
                *count = count.saturating_add(1);
            }
            blocks
        };
        let installed =
            webkit_filter::install(&platform.controller(), &platform.environment(), block);
        if let Err(error) = &installed {
            eprintln!("Shields konnten nicht installiert werden: {error}");
        }
        if installed.is_err() || !block_cookies {
            done(installed.is_ok());
            return;
        }
        let answered = done.clone();
        let requested =
            webkit_filter::block_third_party_cookies(&platform.controller(), move |result| {
                if let Err(error) = &result {
                    eprintln!("Drittanbieter-Cookies nicht gesperrt: {error}");
                }
                answered(result.is_ok());
            });
        if let Err(error) = requested {
            eprintln!("Drittanbieter-Cookies nicht gesperrt: {error}");
            done(false);
        }
    });
    if result.is_err() {
        finish(false);
    }
}

/// macOS: noch kein nativer Filter (siehe ARBEITSANWEISUNG.md). Nur Strikt hält die erste
/// Adresse zurück; ohne Strikt darf sie laden.
#[cfg(not(any(target_os = "linux", windows)))]
fn install_shields(
    app: &AppHandle,
    webview: &Webview,
    _rules: Option<PageRules>,
    first: Option<u64>,
    fail_closed: bool,
) {
    match first {
        Some(id) => first_load_failed(app, webview.label(), id),
        None if !fail_closed => {
            start_first_load(app, webview, None);
        }
        None => {}
    }
}

#[cfg(target_os = "linux")]
fn blank_url() -> Url {
    Url::parse("about:blank").expect("about:blank ist eine gültige URL")
}

/// Entscheidet über Downloads und führt Buch. `true` = herunterladen erlauben.
/// Ohne die Erlaubnis „Automatische Downloads“ startet je Tab höchstens ein Download in
/// diesem Zeitraum.
const DOWNLOAD_PAUSE: Duration = Duration::from_secs(5);

fn download_burst(last: Option<Instant>, now: Instant, allowed: bool) -> bool {
    !allowed && last.is_some_and(|last| now.duration_since(last) < DOWNLOAD_PAUSE)
}

fn handle_download(app: &AppHandle, webview: &Webview, event: DownloadEvent<'_>) -> bool {
    match event {
        DownloadEvent::Requested { url, destination } => {
            let suggested = destination
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let state = app.state::<AppState>();
            let begun = lock(&state.host).begin_download(&url, &suggested);
            let Some((id, file_name)) = begun else {
                return false;
            };

            let page = webview
                .url()
                .map_or_else(|_| url.to_string(), |page| page.to_string());
            let allowed = page_profile(app, &page)
                .settings
                .automatic_downloads_enabled;
            let now = Instant::now();
            let burst = {
                let mut guard = lock(&state.download_guard);
                let label = webview.label().to_string();
                let burst = download_burst(guard.last.get(&label).copied(), now, allowed);
                if burst {
                    *guard.refused.entry(url.to_string()).or_default() += 1;
                } else {
                    guard.last.insert(label, now);
                }
                burst
            };
            if burst {
                lock(&state.host).block_download(&id);
                apply_later(app, Command::GetState);
                return false;
            }

            let Some(dir) = download_directory(app) else {
                lock(&state.host).finish_download(&id, false, None);
                apply_later(app, Command::GetState);
                return false;
            };
            *destination = downloads::unique_path(&dir, &file_name);

            lock(&state.pending_downloads)
                .entry(url.to_string())
                .or_default()
                .push_back(id);
            apply_later(app, Command::GetState);
            true
        }
        DownloadEvent::Finished { url, path, success } => {
            let state = app.state::<AppState>();
            if !success {
                let mut guard = lock(&state.download_guard);
                if let Some(count) = guard
                    .refused
                    .get_mut(url.as_str())
                    .filter(|count| **count > 0)
                {
                    *count -= 1;
                    return true;
                }
            }
            let id = lock(&state.pending_downloads)
                .get_mut(url.as_str())
                .and_then(VecDeque::pop_front);
            if let Some(id) = id {
                let name = path
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned());
                lock(&state.host).finish_download(&id, success, name);
                apply_later(app, Command::GetState);
            }
            true
        }
        _ => true,
    }
}

/// Schreibt die Lesezeichen als `bookmarks.html` in den Download-Ordner (nie überschreiben).
fn export_bookmarks(app: &AppHandle) -> Response {
    let state = app.state::<AppState>();
    let html = lock(&state.host).bookmarks_html();
    let Some(dir) = download_directory(app) else {
        return Response::Error {
            message: "Kein Download-Ordner verfügbar".into(),
        };
    };
    let path = downloads::unique_path(&dir, "bookmarks.html");
    match std::fs::write(&path, html) {
        Ok(()) => {
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                reveal_in_file_manager(&dir, name);
            }
            lock(&state.host).handle(Command::GetState)
        }
        Err(error) => Response::Error {
            message: format!("Export fehlgeschlagen: {error}"),
        },
    }
}

/// Sync-Datei: Lesezeichen als HTML, mit der Passphrase verschlüsselt (Verlauf, Passwörter und
/// Einstellungen gehören bewusst nicht dazu). Die Passphrase wird nirgends gespeichert.
fn export_sync(app: &AppHandle, passphrase: &str) -> Response {
    let state = app.state::<AppState>();
    let html = lock(&state.host).bookmarks_html();
    let Some(dir) = download_directory(app) else {
        return Response::Error {
            message: "Kein Download-Ordner verfügbar".into(),
        };
    };
    let sealed = match secure_store::seal_with_passphrase(passphrase, html.as_bytes()) {
        Ok(bytes) => secure_store::armor(&bytes),
        Err(error) => {
            return Response::Error {
                message: error.to_string(),
            };
        }
    };
    let path = downloads::unique_path(&dir, "andromeda-sync.andsync");
    match secure_store::write_atomic_private(&path, sealed.as_bytes()) {
        Ok(()) => {
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                reveal_in_file_manager(&dir, name);
            }
            lock(&state.host).handle(Command::GetState)
        }
        Err(error) => Response::Error {
            message: format!("Export fehlgeschlagen: {error}"),
        },
    }
}

/// Zeigt eine fertige Datei im Dateimanager. Öffnet sie nie; der Name wird noch einmal bereinigt,
/// und die Datei muss direkt im Download-Ordner liegen.
fn reveal_in_file_manager(dir: &std::path::Path, file_name: &str) {
    let safe = downloads::sanitize_file_name(file_name);
    let path = dir.join(&safe);
    if safe != file_name || !path.is_file() {
        return;
    }
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open")
        .arg("-R")
        .arg(&path)
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(dir).spawn();
    if let Err(error) = result {
        eprintln!("Dateimanager konnte nicht geöffnet werden: {error}");
    }
}

/// Der Download-Ordner des Systems, sonst ein Ordner im App-Datenverzeichnis.
fn download_directory(app: &AppHandle) -> Option<std::path::PathBuf> {
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir().map(|dir| dir.join("downloads")))
        .ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(global: bool, site: Option<bool>) -> PageProfile {
        PageProfile {
            settings: PrivacySettings {
                camera_enabled: global,
                ..PrivacySettings::default()
            },
            overrides: SitePrivacyOverrides {
                camera_enabled: site,
                ..SitePrivacyOverrides::default()
            },
        }
    }

    #[test]
    fn permission_is_never_granted_without_explicit_site_choice() {
        use PermissionDecision::*;
        let kind = PermissionKind::Camera;
        assert_eq!(
            permission_decision(kind, &profile(true, None)),
            Ask("cameraEnabled")
        );
        assert_eq!(permission_decision(kind, &profile(true, Some(true))), Allow);
        assert_eq!(permission_decision(kind, &profile(true, Some(false))), Deny);
        assert_eq!(permission_decision(kind, &profile(false, Some(true))), Deny);
        assert_eq!(permission_decision(kind, &profile(false, None)), Deny);
        assert_eq!(
            permission_response(kind, &profile(true, None)),
            PermissionResponse::Deny
        );
    }

    #[test]
    fn second_download_right_after_another_needs_permission() {
        let start = Instant::now();
        let soon = start + Duration::from_secs(1);
        assert!(!download_burst(None, soon, false));
        assert!(download_burst(Some(start), soon, false));
        assert!(!download_burst(Some(start), soon, true));
        assert!(!download_burst(Some(start), start + DOWNLOAD_PAUSE, false));
    }

    #[test]
    fn only_idle_silent_background_tabs_sleep() {
        let limit = Duration::from_secs(600);
        assert!(should_sleep(
            Duration::from_secs(600),
            limit,
            false,
            false,
            false,
            false
        ));
        assert!(!should_sleep(
            Duration::from_secs(599),
            limit,
            false,
            false,
            false,
            false
        ));
        assert!(!should_sleep(
            Duration::from_secs(9999),
            limit,
            true,
            false,
            false,
            false
        ));
        assert!(!should_sleep(
            Duration::from_secs(9999),
            limit,
            false,
            true,
            false,
            false
        ));
        assert!(!should_sleep(
            Duration::from_secs(9999),
            limit,
            false,
            false,
            true,
            false
        ));
        assert!(!should_sleep(
            Duration::from_secs(9999),
            limit,
            false,
            false,
            false,
            true
        ));
    }
}
