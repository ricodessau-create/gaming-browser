//! Windows-WebView2-Adapter für persistente Origin-Berechtigungen.
//! COM/unsafe bleibt bewusst in diesem nativen Adapter-Crate isoliert.

use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY,
        COREWEBVIEW2_PERMISSION_KIND_CAMERA,
        COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ,
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
        COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS,
        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
        COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
        ICoreWebView2Controller,
        ICoreWebView2Profile4,
        ICoreWebView2_13,
    },
    SetPermissionStateCompletedHandler,
};
use windows::core::{HSTRING, Interface};

/// Von Andromeda kontrollierte WebView2-Berechtigungsarten.
#[derive(Debug, Clone, Copy)]
pub enum Permission {
    Camera,
    Microphone,
    Geolocation,
    Notifications,
    ClipboardRead,
    AutomaticDownloads,
    Autoplay,
}

/// Entfernt gespeicherte Freigaben/Verweigerungen für deaktivierte Policy-Felder.
/// WebView2 stellt die Entscheidung damit auf Default zurück. Der Tauri-Handler
/// entscheidet nachfolgende Anfragen anhand der aktuellen Andromeda-Policy.
pub fn revoke_disabled_permissions(
    controller: &ICoreWebView2Controller,
    origin: &str,
    disabled: &[Permission],
) -> Result<(), String> {
    if disabled.is_empty() {
        return Ok(());
    }

    let origin = HSTRING::from(origin);
    let result = unsafe {
        let webview = controller
            .CoreWebView2()
            .map_err(|error| error.to_string())?;
        let webview13: ICoreWebView2_13 = webview
            .cast()
            .map_err(|error| error.to_string())?;
        let profile = webview13
            .Profile()
            .map_err(|error| error.to_string())?;
        let profile4: ICoreWebView2Profile4 = profile
            .cast()
            .map_err(|error| error.to_string())?;

        for permission in disabled {
            let kind = match permission {
                Permission::Camera => COREWEBVIEW2_PERMISSION_KIND_CAMERA,
                Permission::Microphone => COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
                Permission::Geolocation => COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
                Permission::Notifications => COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
                Permission::ClipboardRead => COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ,
                Permission::AutomaticDownloads => {
                    COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS
                }
                Permission::Autoplay => COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY,
            };

            let handler = SetPermissionStateCompletedHandler::create(Box::new(|result| {
                if let Err(error) = result {
                    eprintln!("WebView2-Permission-State konnte nicht abgeschlossen werden: {error}");
                }
                Ok(())
            }));
            profile4
                .SetPermissionState(
                    kind,
                    &origin,
                    COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
                    handler,
                )
                .map_err(|error| error.to_string())?;
        }
        Ok::<(), String>(())
    };

    result
}
