//! Dünne, geprüfte Hülle um die WebKit-Content-Filter-C-API (nur Linux).
//!
//! Die Bindings `webkit2gtk` bieten `WebKitUserContentFilterStore` nicht an, daher werden hier
//! die FFI-Funktionen direkt aufgerufen. Das ist der einzige Ort im Projekt mit `unsafe`.
//! Alle Funktionen müssen im GTK-Hauptthread laufen (in Tauri: innerhalb von `with_webview`).

/// Art einer Unterressource (für die Sperrentscheidung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestKind {
    Image,
    Script,
    Other,
}

/// Eine Anfrage einer Seite, wie sie der Windows-Filter meldet.
#[derive(Debug, Clone)]
pub struct Request {
    pub url: String,
    pub page: String,
    pub kind: RequestKind,
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{
    Transfer, block_third_party_cookies, clear_cache, install, install_downloads, install_keys,
    is_playing_audio, page_metrics, set_limits, set_muted,
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::apply;

/// Auf anderen Systemen noch nicht umgesetzt: ruft `done` sofort auf, es wird nichts blockiert.
#[cfg(not(target_os = "linux"))]
pub fn apply<W>(
    _view: &W,
    _store_dir: &std::path::Path,
    _rules: Option<(String, std::sync::Arc<str>)>,
    done: impl FnOnce(bool) + 'static,
) {
    done(true);
}
