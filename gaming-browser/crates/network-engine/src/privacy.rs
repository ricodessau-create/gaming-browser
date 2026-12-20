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
    fn every_policy_field_can_be_overridden_independently() {
        let mut policy = PrivacyPolicy::default();
        let origin = url("https://all-fields.example/");
        let overrides = SitePrivacyOverrides {
            javascript_enabled: Some(false),
            cookies_enabled: Some(false),
            third_party_cookies_enabled: Some(true),
            images_enabled: Some(false),
            popups_enabled: Some(true),
            autoplay_enabled: Some(true),
            clipboard_enabled: Some(true),
            webrtc_enabled: Some(false),
            fingerprinting_protection: Some(false),
            camera_enabled: Some(true),
            microphone_enabled: Some(true),
            location_enabled: Some(true),
            notifications_enabled: Some(true),
            automatic_downloads_enabled: Some(true),
            ad_blocking_enabled: Some(false),
            tracker_blocking_enabled: Some(false),
            youtube_filtering_enabled: Some(false),
        };
        policy.set_site_overrides(&origin, Some(overrides)).unwrap();

        let effective = policy.settings_for(&origin);
        assert!(!effective.javascript_enabled);
        assert!(!effective.cookies_enabled);
        assert!(effective.third_party_cookies_enabled);
        assert!(!effective.images_enabled);
        assert!(effective.popups_enabled);
        assert!(effective.autoplay_enabled);
        assert!(effective.clipboard_enabled);
        assert!(!effective.webrtc_enabled);
        assert!(!effective.fingerprinting_protection);
        assert!(effective.camera_enabled);
        assert!(effective.microphone_enabled);
        assert!(effective.location_enabled);
        assert!(effective.notifications_enabled);
        assert!(effective.automatic_downloads_enabled);
        assert!(!effective.ad_blocking_enabled);
        assert!(!effective.tracker_blocking_enabled);
        assert!(!effective.youtube_filtering_enabled);
    }

    #[test]
    fn policy_round_trip_preserves_global_values_and_site_overrides() {
        let mut policy = PrivacyPolicy::default();
        policy.global.javascript_enabled = false;
        policy.global.cookies_enabled = false;
        let origin = url("https://persisted.example/");
        policy
            .set_site_overrides(
                &origin,
                Some(SitePrivacyOverrides {
                    javascript_enabled: Some(true),
                    images_enabled: Some(false),
                    ..Default::default()
                }),
            )
            .unwrap();

        let encoded = serde_json::to_string(&policy).unwrap();
        let decoded: PrivacyPolicy = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, policy);
        let effective = decoded.settings_for(&origin);
        assert!(effective.javascript_enabled);
        assert!(!effective.cookies_enabled);
        assert!(!effective.images_enabled);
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
}
