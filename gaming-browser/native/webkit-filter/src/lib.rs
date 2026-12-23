//! Dünne, geprüfte Hülle um native WebKit- und WebView2-APIs.
//!
//! Die Bindings `webkit2gtk` bieten `WebKitUserContentFilterStore` nicht an, daher werden hier
//! die FFI-Funktionen direkt aufgerufen. Windows-COM/unsafe für WebView2-Berechtigungen ist
//! ebenfalls ausschließlich in diesem Adapter-Crate gekapselt.

pub use network_engine::NativeShieldRules;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
pub use linux::apply;
#[cfg(target_os = "windows")]
pub use windows::{
    blocked_response, register_shields, register_shields_controller, unregister_shields,
    unregister_shields_controller, Permission as WindowsPermission, revoke_disabled_permissions,
    should_block_request,
};

/// Auf anderen Systemen noch nicht umgesetzt: ruft `done` sofort auf, es wird nichts blockiert.
#[cfg(not(target_os = "linux"))]
pub fn apply<W>(
    _view: &W,
    _store_dir: &std::path::Path,
    _rules: Option<(String, String)>,
    done: impl FnOnce(bool) + 'static,
) {
    // Ohne nativen Adapter darf ein vorhandener Filter niemals als installiert gelten.
    // `false` hält den Aufrufer im Strikt-Modus fail-closed; ohne Regeln ist alles korrekt.
    done(_rules.is_none());
}
