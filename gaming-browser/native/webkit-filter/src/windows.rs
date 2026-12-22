//! Windows-WebView2-Adapter für persistente Origin-Berechtigungen.
//! COM/unsafe bleibt bewusst in diesem nativen Adapter-Crate isoliert.

use network_engine::{NativeShieldRules, ResourceType};
use url::Url;
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
    },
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
        ICoreWebView2Environment,
        ICoreWebView2Profile4,
        ICoreWebView2_13,
    },
    SetPermissionStateCompletedHandler,
};
use windows::core::{HSTRING, Interface};
use windows::Win32::System::Com::IStream;

/// Erstellt eine leere HTTP-403-Antwort für einen durch Shields blockierten Request.
/// Die Funktion baut nur die Antwort; das Setzen auf EventArgs und die Event-Registrierung
/// erfolgen durch den späteren, pro-WebView gehaltenen Interceptor.
pub fn blocked_response(
    environment: &ICoreWebView2Environment,
) -> Result<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2WebResourceResponse, String> {
    let reason = HSTRING::from("Forbidden");
    let headers = HSTRING::from("Content-Length: 0\\r\\nCache-Control: no-store");

    // WebView2 dokumentiert NULL als gültigen Response-Body für leere Antworten.
    unsafe {
        environment
            .CreateWebResourceResponse(None::<&IStream>, 403, &reason, &headers)
            .map_err(|error| error.to_string())
    }
}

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


/// Übersetzt WebView2s ResourceContext in den plattformneutralen Ressourcentyp.
/// Dokumente bleiben grundsätzlich erlaubt: WebView2 unterscheidet hier nicht
/// zuverlässig zwischen Top-Level-Navigation und iframe-Dokument.
fn resource_type(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> ResourceType {
    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
        ResourceType::Document
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        ResourceType::Script
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        ResourceType::Image
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        ResourceType::Stylesheet
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        || context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
    {
        ResourceType::Xhr
    } else {
        ResourceType::Other
    }
}

/// Prüft eine WebView2-Anfrage gegen die gemeinsame Host-Blockliste.
/// Diese Funktion ist die getestete Policy-Grenze; die COM-Eventregistrierung
/// muss vor der ersten Navigation erfolgen und pro Webview gehalten werden.
pub fn should_block_request(
    rules: &NativeShieldRules,
    request_url: &str,
    context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
) -> Result<bool, &'static str> {
    // WebView2-Request-Events liefern keinen verlässlichen Initiator-Origin.
    // Strict darf deshalb niemals stillschweigend wie Standard behandelt werden.
    if rules.strict_third_party {
        return Err(
            "WebView2 kann den initiierenden Frame-Origin hier nicht zuverlässig bestimmen; Strict ist nicht installiert",
        );
    }

    let Ok(url) = Url::parse(request_url) else {
        return Ok(false);
    };
    Ok(rules.blocks_request(&url, resource_type(context)))
}

#[cfg(test)]
mod shields_tests {
    use super::*;

    fn rules() -> NativeShieldRules {
        NativeShieldRules {
            blocked_hosts: vec!["ads.example".to_string()],
            blocked_resource_types: vec![
                ResourceType::Script,
                ResourceType::Image,
                ResourceType::Stylesheet,
                ResourceType::Xhr,
                ResourceType::Other,
            ],
            strict_third_party: false,
        }
    }

    #[test]
    fn standard_blocks_listed_hosts_and_subdomains() {
        let policy = rules();
        assert!(should_block_request(
            &policy,
            "https://ads.example/banner.js",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        ).unwrap());
        assert!(should_block_request(
            &policy,
            "https://cdn.ads.example/pixel",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
        ).unwrap());
        assert!(!should_block_request(
            &policy,
            "https://notads.example/pixel",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
        ).unwrap());
    }

    #[test]
    fn documents_and_non_web_schemes_are_not_blocked() {
        let policy = rules();
        assert!(!should_block_request(
            &policy,
            "https://ads.example/frame",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
        ).unwrap());
        assert!(!should_block_request(
            &policy,
            "file:///ads.example/banner.js",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        ).unwrap());
    }

    #[test]
    fn strict_policy_is_rejected_instead_of_silently_downgraded() {
        let mut policy = rules();
        policy.strict_third_party = true;

        assert!(should_block_request(
            &policy,
            "https://ads.example/banner.js",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        ).is_err());
    }

    #[test]
    fn resource_contexts_map_to_shared_policy_types() {
        assert_eq!(
            resource_type(COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT),
            ResourceType::Script
        );
        assert_eq!(
            resource_type(COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE),
            ResourceType::Image
        );
        assert_eq!(
            resource_type(COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET),
            ResourceType::Stylesheet
        );
        assert_eq!(
            resource_type(COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH),
            ResourceType::Xhr
        );
        assert_eq!(
            resource_type(COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT),
            ResourceType::Document
        );
    }
}
