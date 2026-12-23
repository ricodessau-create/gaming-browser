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
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use browser_host::Host;
use ipc_contract::{Command, Response, StateDto, TabDto};
use licensing::Edition;
use network_engine::{PrivacySettings, strip_tracking_params, upgrade_to_https};
use tauri::webview::{
    DownloadEvent, NewWindowResponse, PageLoadEvent, PermissionResponse, WebviewBuilder,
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
    /// Tab-ID → zuletzt gesetzter Stumm-Zustand der Webview.
    muted: HashMap<String, bool>,
    /// Tab-ID → letzter Zeitpunkt, an dem der Tab aktiv war.
    last_active: HashMap<String, Instant>,
    /// Schlafende Tabs: Webview geschlossen, Adresse bleibt; wird beim Aktivieren neu geladen.
    sleeping: HashSet<String>,
}

/// Nach dieser Zeit ohne Nutzung schläft ein Hintergrund-Tab ein (Speicher frei).
const SLEEP_AFTER: Duration = Duration::from_secs(10 * 60);

struct AppState {
    host: Mutex<Host>,
    pages: Mutex<Pages>,
    /// Sorgt dafür, dass immer nur ein Befehl samt Abgleich läuft.
    serial: Mutex<()>,
    /// Laufende Downloads: Adresse → Kennungen (Reihenfolge der Anfragen).
    pending_downloads: Mutex<HashMap<String, VecDeque<String>>>,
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
    if let Command::RevealDownload { id } = &command {
        let name = lock(&state.host).finished_download_name(id);
        if let (Some(name), Some(dir)) = (name, download_directory(app)) {
            reveal_in_file_manager(&dir, &name);
        }
    }
    if matches!(command, Command::ExportBookmarks) {
        return export_bookmarks(app);
    }
    if matches!(command, Command::ClearBrowsingData) {
        // Cookies, Cache und lokale Daten der Engine löschen (die Webviews teilen sich den Speicher).
        if let Some(webview) = app.get_webview(UI_LABEL) {
            let _ = webview.clear_all_browsing_data();
        }
    }
    let reload_tab = match &command {
        Command::Reload { tab_id } => Some(tab_id.clone()),
        _ => None,
    };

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
        if let Some(webview) = reload_tab.and_then(|id| app.get_webview(&page_label(&id))) {
            let _ = webview.reload();
        }
        let mut snapshot = snapshot;
        mark_sleeping_tabs(app, &mut snapshot);
        let _ = app.emit_to(UI_LABEL, "host-state", &snapshot);
    }

    response
}

fn mark_sleeping_tabs(app: &AppHandle, snapshot: &mut StateDto) {
    let state = app.state::<AppState>();
    let pages = lock(&state.pages);
    for tab in &mut snapshot.tabs {
        tab.is_sleeping = pages.sleeping.contains(&tab.id);
    }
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

fn create_page(
    app: &AppHandle,
    window: &Window,
    tab: &TabDto,
    bounds: Bounds,
    rules: Option<(String, String)>,
    private_mode: bool,
) {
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
    let download_app = app.clone();
    let permission_app = app.clone();

    // Linux lädt grundsätzlich erst nach Filterinstallation. Im strikten Modus bleibt
    // die Seite auch auf Plattformen ohne nativen Filter leer, statt ungeschützt zu starten.
    let fail_closed = lock(&app.state::<AppState>().host).shields_fail_closed() && rules.is_some();
    let defer_load = cfg!(target_os = "linux") || fail_closed;
    let initial = if defer_load {
        Url::parse("about:blank").expect("gültige URL")
    } else {
        url.clone()
    };

    let builder = WebviewBuilder::new(page_label(&tab.id), WebviewUrl::External(initial))
        .incognito(private_mode)
        // Neue Berechtigungsanfragen werden ausschließlich anhand der gespeicherten
        // globalen/Origin-Policy entschieden; unbekannte Fähigkeiten bleiben gesperrt.
        .on_permission_request(move |webview, kind| {
            permission_response(&permission_app, &webview, kind)
        })
        .on_navigation(move |url| allow_navigation(&nav_app, &nav_tab, url))
        .on_page_load(move |_webview, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished)
                && payload.url().scheme() != "about"
            {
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

    // Downloads: nur Webadressen, bereinigter Dateiname, nie überschreiben, nie automatisch öffnen.
    let builder = builder.on_download(move |_webview, event| handle_download(&download_app, event));

    match window.add_child(
        builder,
        LogicalPosition::new(bounds.x, bounds.y),
        LogicalSize::new(bounds.width, bounds.height),
    ) {
        Ok(webview) => {
            apply_page_privacy(&webview, &effective_privacy_settings(app, &tab.url), &global_privacy_settings(app));
            install_shields(
                app,
                &webview,
                rules,
                defer_load.then_some(url),
                false,
                fail_closed,
            );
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
        pages.muted.clear();
        pages.sleeping.clear();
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
        pages.muted.remove(&id);
        pages.last_active.remove(&id);
        pages.sleeping.remove(&id);
    }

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

        match pages.loaded.get(&tab.id).cloned() {
            None => {
                pages.muted.insert(tab.id.clone(), false);
                let rules = shield_rules(app, &tab.url);
                pages.filters.insert(tab.id.clone(), rules_id(&rules));
                create_page(
                    app,
                    &window,
                    tab,
                    bounds.unwrap_or_default(),
                    rules,
                    snapshot.private_mode,
                );
                pages.loaded.insert(tab.id.clone(), tab.url.clone());
            }
            Some(last) if last != tab.url => {
                if let (Some(webview), Ok(url)) = (app.get_webview(&name), tab.url.parse::<Url>()) {
                    apply_page_privacy(&webview, &effective_privacy_settings(app, &tab.url), &global_privacy_settings(app));
                    let _ = webview.navigate(url);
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
                let fail_closed = lock(&app.state::<AppState>().host).shields_fail_closed();
                install_shields(app, &webview, rules, None, true, fail_closed);
            }
            pages.filters.insert(tab.id.clone(), wanted);
        }

        if pages.muted.get(&tab.id).copied().unwrap_or(false) != tab.is_muted {
            if let Some(webview) = app.get_webview(&name) {
                set_page_muted(&webview, tab.is_muted);
                pages.muted.insert(tab.id.clone(), tab.is_muted);
            }
        }

        if let Some(webview) = app.get_webview(&name) {
            // Änderungen an globalen oder Website-Regeln auf bestehende Webviews übertragen.
            apply_page_privacy(&webview, &effective_privacy_settings(app, &tab.url), &global_privacy_settings(app));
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

/// Entscheidet neue Webview-Berechtigungsanfragen anhand der effektiven Origin-Policy.
/// Unbekannte oder nicht unterstützte Berechtigungsarten bleiben standardmäßig gesperrt.
fn permission_response(
    app: &AppHandle,
    webview: &Webview,
    kind: tauri::webview::PermissionKind,
) -> PermissionResponse {
    let Ok(url) = webview.url() else {
        return PermissionResponse::Deny;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return PermissionResponse::Deny;
    }

    let policy = effective_privacy_settings(app, url.as_str());
    let allowed = match kind {
        tauri::webview::PermissionKind::Camera => policy.camera_enabled,
        tauri::webview::PermissionKind::Microphone => policy.microphone_enabled,
        tauri::webview::PermissionKind::Geolocation => policy.location_enabled,
        tauri::webview::PermissionKind::Notifications => policy.notifications_enabled,
        tauri::webview::PermissionKind::ClipboardRead => policy.clipboard_enabled,
        tauri::webview::PermissionKind::AutomaticDownloads => {
            policy.automatic_downloads_enabled
        }
        tauri::webview::PermissionKind::Autoplay => policy.autoplay_enabled,
        _ => false,
    };

    if allowed {
        PermissionResponse::Allow
    } else {
        PermissionResponse::Deny
    }
}

/// Löst die effektive Policy für die URL auf (globale Werte plus Origin-Ausnahme).
fn effective_privacy_settings(app: &AppHandle, page_url: &str) -> PrivacySettings {
    let Ok(url) = Url::parse(page_url) else {
        return PrivacySettings::default();
    };
    let state = app.state::<AppState>();
    lock(&state.host).privacy_policy().settings_for(&url)
}

/// Globale Cookie-Vorgaben: WebKitGTK verwaltet die Annahmepolicy pro WebsiteDataManager.
fn global_privacy_settings(app: &AppHandle) -> PrivacySettings {
    lock(&app.state::<AppState>().host).privacy_policy().global
}

/// Setzt die von WebKitGTK direkt unterstützten Privacy-Schalter auf der Seiten-Webview.
/// Nicht unterstützte Felder bleiben ausdrücklich ohne Wirkung und werden nicht simuliert.
#[cfg(target_os = "linux")]
fn apply_page_privacy(webview: &Webview, policy: &PrivacySettings, global: &PrivacySettings) {
    use webkit2gtk::{SettingsExt, WebViewExt};
    use webkit2gtk::{CookieAcceptPolicy, CookieManagerExt, WebsiteDataManagerExt};
    let policy = policy.clone();
    let global = global.clone();
    if let Err(error) = webview.with_webview(move |platform| {
        let view = platform.inner();
        if let Some(settings) = view.settings() {
            settings.set_enable_javascript(policy.javascript_enabled);
            settings.set_auto_load_images(policy.images_enabled);
            settings.set_javascript_can_access_clipboard(policy.clipboard_enabled);
            settings.set_javascript_can_open_windows_automatically(policy.popups_enabled);
            // WebKitGTK verlangt bei deaktiviertem Autoplay eine explizite Nutzeraktion.
            settings.set_media_playback_requires_user_gesture(!policy.autoplay_enabled);
            // WebRTC ist eine eigenständige Engine-Funktion; bei deaktivierter Policy abschalten.
            settings.set_enable_webrtc(policy.webrtc_enabled);
        }
        // CookieManager gilt pro WebsiteDataManager, nicht pro Origin.
        if let Some(manager) = view.website_data_manager().and_then(|data| data.cookie_manager()) {
            let cookie_policy = if !global.cookies_enabled {
                CookieAcceptPolicy::Never
            } else if global.third_party_cookies_enabled {
                CookieAcceptPolicy::Always
            } else {
                CookieAcceptPolicy::NoThirdParty
            };
            manager.set_accept_policy(cookie_policy);
        }
    }) {
        eprintln!("Privacy-Policy konnte nicht auf WebKitGTK angewendet werden: {error}");
    }
}

#[cfg(target_os = "windows")]
fn apply_page_privacy(webview: &Webview, policy: &PrivacySettings, _global: &PrivacySettings) {
    use webkit_filter::WindowsPermission as Permission;

    let Ok(url) = webview.url() else {
        return;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return;
    }

    let origin = url.origin().ascii_serialization();
    let mut disabled = Vec::new();
    if !policy.camera_enabled {
        disabled.push(Permission::Camera);
    }
    if !policy.microphone_enabled {
        disabled.push(Permission::Microphone);
    }
    if !policy.location_enabled {
        disabled.push(Permission::Geolocation);
    }
    if !policy.notifications_enabled {
        disabled.push(Permission::Notifications);
    }
    if !policy.clipboard_enabled {
        disabled.push(Permission::ClipboardRead);
    }
    if !policy.automatic_downloads_enabled {
        disabled.push(Permission::AutomaticDownloads);
    }
    if !policy.autoplay_enabled {
        disabled.push(Permission::Autoplay);
    }

    if disabled.is_empty() {
        return;
    }

    if let Err(error) = webview.with_webview(move |platform| {
        if let Err(error) = webkit_filter::revoke_disabled_permissions(
            &platform.controller(),
            &origin,
            &disabled,
        ) {
            eprintln!("WebView2-Berechtigungen für {origin} konnten nicht zurückgesetzt werden: {error}");
        }
    }) {
        eprintln!("WebView2-Zugriff für Berechtigungswiderruf fehlgeschlagen: {error}");
    }
}

#[cfg(target_os = "macos")]
fn apply_page_privacy(_webview: &Webview, _policy: &PrivacySettings, _global: &PrivacySettings) {
    // WKWebView bietet derzeit keine gleichwertige API zum gezielten Zurücksetzen
    // persistenter Origin-Berechtigungen; siehe ARBEITSANWEISUNG.md.
}

/// Schaltet den Ton einer Seiten-Webview stumm (nur Linux/WebKitGTK; sonst wirkungslos).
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

#[cfg(not(target_os = "linux"))]
fn set_page_muted(_webview: &Webview, _muted: bool) {}

/// Spielt die Seite gerade Ton ab? Im Zweifel `true`, damit nie ein laufender Tab einschläft.
#[cfg(target_os = "linux")]
fn page_plays_audio(webview: &Webview) -> bool {
    use webkit2gtk::WebViewExt;
    let (sender, receiver) = std::sync::mpsc::channel();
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

#[cfg(not(target_os = "linux"))]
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

/// Schaltet lange ungenutzte Hintergrund-Tabs in den Schlaf (Webview schließen, Adresse behalten).
fn sleep_idle_tabs(app: &AppHandle, limit: Duration) {
    let state = app.state::<AppState>();
    let _serial = lock(&state.serial);
    let (active, pinned, game_tabs): (Option<String>, HashSet<String>, HashSet<String>) =
        match lock(&state.host).handle(Command::GetState) {
            Response::State(snapshot) => {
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
    let candidates: Vec<String> = {
        let pages = lock(&state.pages);
        pages
            .loaded
            .keys()
            .filter(|id| {
                let idle = pages
                    .last_active
                    .get(*id)
                    .map_or(Duration::ZERO, Instant::elapsed);
                !pages.sleeping.contains(*id)
                    && should_sleep(
                        idle,
                        limit,
                        active.as_deref() == Some(id.as_str()),
                        pinned.contains(*id),
                        false,
                        game_tabs.contains(*id),
                    )
            })
            .cloned()
            .collect()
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

            // Schlüssel für die lokalen Dateien. Fehlt er, startet der Browser lieber
            // ohne Sitzung/Verlauf zu schreiben als im Klartext (None = Klartext nur in Tests).
            let key = app
                .path()
                .app_data_dir()
                .ok()
                .and_then(|dir| secure_store::default_key(&dir).ok());
            let session_path = key.as_ref().and(session_path);

            app.manage(AppState {
                pending_downloads: Mutex::new(HashMap::new()),
                host: Mutex::new(Host::with_key(session_path, Edition::Free, key)),
                pages: Mutex::new(Pages::default()),
                serial: Mutex::new(()),
            });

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
            window.add_child(
                WebviewBuilder::new(UI_LABEL, WebviewUrl::App("index.html".into()))
                    .auto_resize()
                    .on_download(move |_webview, event| handle_download(&ui_app, event)),
                LogicalPosition::new(0.0, 0.0),
                size,
            )?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Andromeda konnte nicht gestartet werden");
}

/// Plattformneutrale Regeln für den nativen Windows-WebView2-Interceptor.
/// Verwendet dieselbe Host-Policy und dieselben Website-Ausnahmen wie der Linux-Filter.
#[cfg(target_os = "windows")]
fn windows_native_shield_rules(
    app: &AppHandle,
    tab_url: &str,
) -> Option<network_engine::NativeShieldRules> {
    let host_name = Url::parse(tab_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string));
    lock(&app.state::<AppState>().host).native_shield_rules(host_name.as_deref())
}

/// Regeln für die Seite `tab_url` laut aktuellem Shields-Zustand des Hosts.
fn shield_rules(app: &AppHandle, tab_url: &str) -> Option<(String, String)> {
    let host_name = Url::parse(tab_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string));
    let state = app.state::<AppState>();
    let json = lock(&state.host).webkit_rules(host_name.as_deref())?;
    Some((rules_digest(&json), json))
}

fn rules_id(rules: &Option<(String, String)>) -> String {
    rules.as_ref().map(|(id, _)| id.clone()).unwrap_or_default()
}

/// Stabile Kennung (FNV-1a) – gleiche Regeln teilen sich eine gespeicherte Filterdatei.
fn rules_digest(json: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in json.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("shields-{hash:016x}")
}

/// Setzt den Content-Blocker einer Seiten-Webview. Danach wird optional die Zielseite geladen
/// bzw. die Seite neu geladen (wenn sich die Regeln bei laufender Seite ändern).
#[cfg(target_os = "linux")]
fn install_shields(
    app: &AppHandle,
    webview: &Webview,
    rules: Option<(String, String)>,
    then_load: Option<Url>,
    reload: bool,
    fail_closed: bool,
) {
    let store_dir = app
        .path()
        .app_data_dir()
        .map(|dir| dir.join("shield-filters"))
        .unwrap_or_else(|_| std::env::temp_dir().join("andromeda-shield-filters"));
    let after = webview.clone();
    let fallback_load = then_load.clone();
    if let Err(error) = webview.with_webview(move |platform| {
        let view = platform.inner();
        webkit_filter::apply(&view, &store_dir, rules, move |ok| {
            if !ok {
                eprintln!("Shields: Filter fehlgeschlagen (Seite ungefiltert)");
                if fail_closed {
                    // Strikt: nicht ungefiltert laden; die Seite bleibt leer.
                    let _ = after.navigate(blank_url());
                    return;
                }
            }
            if let Some(url) = then_load {
                let _ = after.navigate(url);
            } else if reload {
                let _ = after.reload();
            }
        });
    }) {
        eprintln!("Shields konnten nicht installiert werden: {error}");
        if fail_closed {
            // Auch ein Fehler beim Zugriff auf die native Webview darf Strikt nicht umgehen.
            let _ = webview.navigate(blank_url());
        } else if let Some(url) = fallback_load {
            let _ = webview.navigate(url);
        }
    }
}

/// Windows/macOS: noch kein nativer Filter (siehe ARBEITSANWEISUNG.md).
/// Im Strikt-Modus bleibt eine Seite mit benötigten, aber nicht verfügbaren Filtern leer.
/// Ohne Filterregeln ist die Navigation sicher; außerhalb des Strikt-Modus wird die
/// Seite wie bisher ohne nativen Filter fortgesetzt.
#[cfg(not(target_os = "linux"))]
fn install_shields(
    _app: &AppHandle,
    webview: &Webview,
    rules: Option<(String, String)>,
    then_load: Option<Url>,
    reload: bool,
    fail_closed: bool,
) {
    if rules.is_some() && fail_closed {
        eprintln!("Shields: nativer Filter auf dieser Plattform nicht verfügbar; Strikt-Modus blockiert Navigation");
        return;
    }

    if let Some(url) = then_load {
        let _ = webview.navigate(url);
    } else if reload {
        let _ = webview.reload();
    }
}

#[cfg(target_os = "linux")]
fn blank_url() -> Url {
    Url::parse("about:blank").expect("about:blank ist eine gültige URL")
}

/// Entscheidet über Downloads und führt Buch. `true` = herunterladen erlauben.
fn handle_download(app: &AppHandle, event: DownloadEvent<'_>) -> bool {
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
