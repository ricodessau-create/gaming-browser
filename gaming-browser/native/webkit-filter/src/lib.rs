//! Dünne, geprüfte Hülle um die WebKit-Content-Filter-C-API (nur Linux).
//!
//! Die Bindings `webkit2gtk` bieten `WebKitUserContentFilterStore` nicht an, daher werden hier
//! die FFI-Funktionen direkt aufgerufen. Das ist der einzige Ort im Projekt mit `unsafe`.
//! Alle Funktionen müssen im GTK-Hauptthread laufen (in Tauri: innerhalb von `with_webview`).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::apply;

/// Auf anderen Systemen noch nicht umgesetzt: ruft `done` sofort auf, es wird nichts blockiert.
#[cfg(not(target_os = "linux"))]
pub fn apply<W>(
    _view: &W,
    _store_dir: &std::path::Path,
    _rules: Option<(String, String)>,
    done: impl FnOnce(bool) + 'static,
) {
    done(true);
}
