//! Typisiertes Policy-Modell für globale Website-Einstellungen und Origin-Ausnahmen.
//! Die Durchsetzung erfolgt durch die jeweiligen nativen Webview-Adapter.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use url::Url;

/// Globale Vorgaben. Sichere Defaults schränken aktive Berechtigungen und Drittanbieterzugriffe ein.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrivacySettings {
    pub javascript_enabled: bool,
    pub cookies_enabled: bool,
    pub third_party_cookies_enabled: bool,
    pub images_enabled: bool,
    pub popups_enabled: bool,
    pub autoplay_enabled: bool,
    pub clipboard_enabled: bool,
    pub webrtc_enabled: bool,
    pub fingerprinting_protection: bool,
    pub camera_enabled: bool,
    pub microphone_enabled: bool,
    pub location_enabled: bool,
    pub notifications_enabled: bool,
    pub automatic_downloads_enabled: bool,
    pub ad_blocking_enabled: bool,
    pub tracker_blocking_enabled: bool,
    pub youtube_filtering_enabled: bool,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self {
            javascript_enabled: true,
            cookies_enabled: true,
            third_party_cookies_enabled: false,
            images_enabled: true,
            popups_enabled: false,
            autoplay_enabled: false,
            clipboard_enabled: false,
            webrtc_enabled: true,
            fingerprinting_protection: true,
            camera_enabled: false,
            microphone_enabled: false,
            location_enabled: false,
            notifications_enabled: false,
            automatic_downloads_enabled: false,
            ad_blocking_enabled: true,
            tracker_blocking_enabled: true,
            youtube_filtering_enabled: true,
        }
    }
}

impl PrivacySettings {
    /// Keine zusätzlichen Inhaltsregeln: nur Shields entscheiden.
    pub fn unrestricted_content() -> Self {
        Self {
            third_party_cookies_enabled: true,
            ..Self::default()
        }
    }

    /// JavaScript, das vor allen Seitenskripten läuft und die Schalter durchsetzt, für die es
    /// keine verlässliche Engine-Einstellung auf allen Plattformen gibt. Leer = nichts zu tun.
    /// Das ist eine Hürde, keine Sandbox: Berechtigungen werden zusätzlich nativ abgelehnt.
    pub fn page_script(&self) -> String {
        let flags = [
            ("cookies", !self.cookies_enabled),
            ("popups", !self.popups_enabled),
            ("autoplay", !self.autoplay_enabled),
            ("clipboard", !self.clipboard_enabled),
            ("webrtc", !self.webrtc_enabled),
            ("fingerprint", self.fingerprinting_protection),
        ];
        let active: Vec<String> = flags
            .iter()
            .filter(|(_, on)| *on)
            .map(|(name, _)| format!("\"{name}\":true"))
            .collect();
        let mut script = String::new();
        if !active.is_empty() {
            script = format!(
                "({})({{{}}});",
                include_str!("page_guard.js"),
                active.join(",")
            );
        }
        if self.ad_blocking_enabled {
            script.push_str(&format!("({})();", include_str!("cosmetic.js")));
        }
        if self.youtube_filtering_enabled {
            script.push_str(&format!(";({})();", include_str!("youtube.js")));
        }
        script
    }
}

/// Optionale Website-Ausnahmen. None bedeutet: globale Vorgabe übernehmen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SitePrivacyOverrides {
    pub javascript_enabled: Option<bool>,
    pub cookies_enabled: Option<bool>,
    pub third_party_cookies_enabled: Option<bool>,
    pub images_enabled: Option<bool>,
    pub popups_enabled: Option<bool>,
    pub autoplay_enabled: Option<bool>,
    pub clipboard_enabled: Option<bool>,
    pub webrtc_enabled: Option<bool>,
    pub fingerprinting_protection: Option<bool>,
    pub camera_enabled: Option<bool>,
    pub microphone_enabled: Option<bool>,
    pub location_enabled: Option<bool>,
    pub notifications_enabled: Option<bool>,
    pub automatic_downloads_enabled: Option<bool>,
    pub ad_blocking_enabled: Option<bool>,
    pub tracker_blocking_enabled: Option<bool>,
    pub youtube_filtering_enabled: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrivacyPolicy {
    pub global: PrivacySettings,
    /// Schlüssel sind normalisierte Origins (Schema, Host und Port), keine beliebigen URLs.
    pub sites: HashMap<String, SitePrivacyOverrides>,
}

impl PrivacyPolicy {
    /// Liefert die effektiven Einstellungen für einen gültigen HTTP(S)-Origin.
    pub fn settings_for(&self, url: &Url) -> PrivacySettings {
        let Some(origin) = http_origin(url) else {
            return self.global.clone();
        };
        let Some(overrides) = self.sites.get(&origin) else {
            return self.global.clone();
        };

        let mut settings = self.global.clone();
        macro_rules! apply {
            ($($field:ident),+ $(,)?) => {$(
                if let Some(value) = overrides.$field {
                    settings.$field = value;
                }
            )+};
        }
        apply!(
            javascript_enabled,
            cookies_enabled,
            third_party_cookies_enabled,
            images_enabled,
            popups_enabled,
            autoplay_enabled,
            clipboard_enabled,
            webrtc_enabled,
            fingerprinting_protection,
            camera_enabled,
            microphone_enabled,
            location_enabled,
            notifications_enabled,
            automatic_downloads_enabled,
            ad_blocking_enabled,
            tracker_blocking_enabled,
            youtube_filtering_enabled,
        );
        settings
    }

    /// Die gespeicherten Ausnahmen für die Website von `url` (leer, wenn es keine gibt).
    pub fn overrides_for(&self, url: &Url) -> SitePrivacyOverrides {
        http_origin(url)
            .and_then(|origin| self.sites.get(&origin).cloned())
            .unwrap_or_default()
    }

    /// Setzt oder entfernt eine Ausnahme. Nicht-Web-Origins werden abgelehnt.
    pub fn set_site_overrides(
        &mut self,
        url: &Url,
        overrides: Option<SitePrivacyOverrides>,
    ) -> Result<String, &'static str> {
        let origin =
            http_origin(url).ok_or("Nur HTTP- und HTTPS-Websites können Ausnahmen erhalten")?;
        match overrides {
            Some(value) if value != SitePrivacyOverrides::default() => {
                self.sites.insert(origin.clone(), value);
            }
            Some(_) | None => {
                self.sites.remove(&origin);
            }
        }
        Ok(origin)
    }
}

fn http_origin(url: &Url) -> Option<String> {
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }
    Some(url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(value: &str) -> Url {
        Url::parse(value).unwrap()
    }

    #[test]
    fn defaults_allow_normal_site_content_but_deny_sensitive_capabilities() {
        let settings = PrivacySettings::default();
        assert!(settings.javascript_enabled);
        assert!(settings.cookies_enabled);
        assert!(!settings.third_party_cookies_enabled);
        assert!(!settings.popups_enabled);
        assert!(!settings.camera_enabled);
        assert!(!settings.microphone_enabled);
        assert!(!settings.location_enabled);
        assert!(!settings.notifications_enabled);
        assert!(settings.ad_blocking_enabled);
        assert!(settings.tracker_blocking_enabled);
    }

    #[test]
    fn site_override_changes_only_explicitly_selected_settings() {
        let mut policy = PrivacyPolicy::default();
        let origin = url("https://trusted.example/path?secret=1");
        policy
            .set_site_overrides(
                &origin,
                Some(SitePrivacyOverrides {
                    javascript_enabled: Some(false),
                    camera_enabled: Some(true),
                    ..Default::default()
                }),
            )
            .unwrap();

        let effective = policy.settings_for(&url("https://trusted.example/another-path"));
        assert!(!effective.javascript_enabled);
        assert!(effective.camera_enabled);
        assert!(!effective.microphone_enabled);
        assert!(!effective.location_enabled);
        assert!(
            policy
                .settings_for(&url("https://other.example/"))
                .javascript_enabled
        );
    }

    #[test]
    fn origins_include_scheme_and_port_but_ignore_path_and_query() {
        let mut policy = PrivacyPolicy::default();
        let origin = url("http://example.test:8080/a");
        policy
            .set_site_overrides(
                &origin,
                Some(SitePrivacyOverrides {
                    images_enabled: Some(false),
                    ..Default::default()
                }),
            )
            .unwrap();

        assert!(
            !policy
                .settings_for(&url("http://example.test:8080/b?x=1"))
                .images_enabled
        );
        assert!(
            policy
                .settings_for(&url("https://example.test:8080/b"))
                .images_enabled
        );
        assert!(
            policy
                .settings_for(&url("http://example.test/b"))
                .images_enabled
        );
    }

    #[test]
    fn removing_site_override_restores_global_policy() {
        let mut policy = PrivacyPolicy::default();
        let origin = url("https://example.test/");
        policy
            .set_site_overrides(
                &origin,
                Some(SitePrivacyOverrides {
                    cookies_enabled: Some(false),
                    ..Default::default()
                }),
            )
            .unwrap();
        policy.set_site_overrides(&origin, None).unwrap();
        assert!(policy.settings_for(&origin).cookies_enabled);
        assert!(policy.sites.is_empty());
    }

    #[test]
    fn non_web_schemes_cannot_receive_site_exceptions() {
        let mut policy = PrivacyPolicy::default();
        assert!(
            policy
                .set_site_overrides(
                    &url("file:///tmp/test.html"),
                    Some(SitePrivacyOverrides::default())
                )
                .is_err()
        );
    }

    #[test]
    fn cosmetic_hiding_follows_the_ad_blocking_toggle() {
        let mut settings = PrivacySettings::default();
        assert!(settings.page_script().contains("adsbygoogle"));
        settings.ad_blocking_enabled = false;
        assert!(!settings.page_script().contains("adsbygoogle"));
    }
}
