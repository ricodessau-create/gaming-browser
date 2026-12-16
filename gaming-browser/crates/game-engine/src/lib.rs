#![forbid(unsafe_code)]
//! Game Mode (Opera GX GX Control): RAM-, CPU- und Netzwerk-Limiter,
//! Hintergrund-Tabs stummschalten, automatische Erkennung von Spieleseiten.

use resource_manager::ResourcePolicy;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameModeProfile {
    pub ram_limit_mb: Option<u64>,
    pub cpu_limit_percent: Option<u8>,
    /// Bandbreitenlimit für Hintergrund-Tabs in kbit/s.
    pub network_limit_kbps: Option<u32>,
    pub mute_background_tabs: bool,
    pub sleep_background_tabs_after_secs: u64,
    pub fps_overlay: bool,
    /// Game Mode automatisch auf bekannten Spieleseiten einschalten.
    pub auto_enable_on_game_sites: bool,
}

impl Default for GameModeProfile {
    fn default() -> Self {
        Self {
            ram_limit_mb: Some(4096),
            cpu_limit_percent: Some(60),
            network_limit_kbps: None,
            mute_background_tabs: true,
            sleep_background_tabs_after_secs: 60,
            fps_overlay: false,
            auto_enable_on_game_sites: true,
        }
    }
}

impl GameModeProfile {
    /// Wertebereiche absichern (CPU 1–100 %, mindestens 256 MB RAM).
    pub fn sanitized(mut self) -> Self {
        self.cpu_limit_percent = self.cpu_limit_percent.map(|value| value.clamp(1, 100));
        self.ram_limit_mb = self.ram_limit_mb.map(|value| value.max(256));
        self.network_limit_kbps = self.network_limit_kbps.map(|value| value.max(16));
        self
    }
}

const GAME_SITES: &[&str] = &[
    "poki.com",
    "crazygames.com",
    "itch.io",
    "miniclip.com",
    "kongregate.com",
    "newgrounds.com",
    "geforcenow.com",
    "play.geforcenow.com",
    "xbox.com",
    "cloud.gaming",
    "luna.amazon.com",
    "twitch.tv",
    "store.steampowered.com",
    "steamcommunity.com",
    "krunker.io",
    "slither.io",
    "agar.io",
    "lichess.org",
];

pub fn is_game_site(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();

    GAME_SITES
        .iter()
        .any(|site| host == *site || host.ends_with(&format!(".{site}")))
}

#[derive(Debug, Clone, Default)]
pub struct GameModeController {
    profile: GameModeProfile,
    enabled: bool,
    auto_activated: bool,
}

impl GameModeController {
    pub fn new(profile: GameModeProfile) -> Self {
        Self {
            profile: profile.sanitized(),
            enabled: false,
            auto_activated: false,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn profile(&self) -> &GameModeProfile {
        &self.profile
    }

    pub fn set_profile(&mut self, profile: GameModeProfile) {
        self.profile = profile.sanitized();
    }

    /// Manuelles Umschalten. Hebt eine automatische Aktivierung auf.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.auto_activated = false;
    }

    /// Reagiert auf eine Navigation im aktiven Tab.
    /// Gibt `true` zurück, wenn sich der Game-Mode-Zustand geändert hat.
    pub fn observe_navigation(&mut self, url: &Url) -> bool {
        if !self.profile.auto_enable_on_game_sites {
            return false;
        }

        let on_game_site = is_game_site(url);

        if on_game_site && !self.enabled {
            self.enabled = true;
            self.auto_activated = true;
            return true;
        }

        if !on_game_site && self.enabled && self.auto_activated {
            self.enabled = false;
            self.auto_activated = false;
            return true;
        }

        false
    }

    /// Aktuell gültige Ressourcen-Policy.
    pub fn resource_policy(&self) -> ResourcePolicy {
        if self.enabled {
            ResourcePolicy {
                sleep_after_secs: Some(self.profile.sleep_background_tabs_after_secs),
                memory_limit_mb: self.profile.ram_limit_mb,
                cpu_limit_percent: self.profile.cpu_limit_percent,
            }
        } else {
            ResourcePolicy::default()
        }
    }

    /// Ob Hintergrund-Tabs gerade stummgeschaltet werden sollen.
    pub fn should_mute_background_tabs(&self) -> bool {
        self.enabled && self.profile.mute_background_tabs
    }

    pub fn network_limit_kbps(&self) -> Option<u32> {
        if self.enabled {
            self.profile.network_limit_kbps
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(value: &str) -> Url {
        Url::parse(value).unwrap()
    }

    #[test]
    fn game_sites_are_detected_including_subdomains() {
        assert!(is_game_site(&url("https://www.poki.com/de")));
        assert!(is_game_site(&url("https://someone.itch.io/game")));
        assert!(!is_game_site(&url("https://example.com")));
        assert!(!is_game_site(&url("https://notpoki.com")));
    }

    #[test]
    fn disabled_mode_uses_default_policy() {
        let controller = GameModeController::default();

        assert_eq!(controller.resource_policy(), ResourcePolicy::default());
        assert!(!controller.should_mute_background_tabs());
        assert_eq!(controller.network_limit_kbps(), None);
    }

    #[test]
    fn enabled_mode_applies_profile_limits() {
        let mut controller = GameModeController::new(GameModeProfile {
            network_limit_kbps: Some(2000),
            ..GameModeProfile::default()
        });
        controller.set_enabled(true);

        let policy = controller.resource_policy();
        assert_eq!(policy.memory_limit_mb, Some(4096));
        assert_eq!(policy.cpu_limit_percent, Some(60));
        assert_eq!(policy.sleep_after_secs, Some(60));
        assert!(controller.should_mute_background_tabs());
        assert_eq!(controller.network_limit_kbps(), Some(2000));
    }

    #[test]
    fn auto_mode_follows_navigation_but_respects_manual_choice() {
        let mut controller = GameModeController::default();

        assert!(controller.observe_navigation(&url("https://poki.com/")));
        assert!(controller.is_enabled());

        assert!(controller.observe_navigation(&url("https://example.com/")));
        assert!(!controller.is_enabled());

        // Manuell eingeschaltet: Navigation weg von Spieleseiten schaltet nicht aus.
        controller.set_enabled(true);
        assert!(!controller.observe_navigation(&url("https://example.com/")));
        assert!(controller.is_enabled());
    }

    #[test]
    fn auto_mode_can_be_disabled() {
        let mut controller = GameModeController::new(GameModeProfile {
            auto_enable_on_game_sites: false,
            ..GameModeProfile::default()
        });

        assert!(!controller.observe_navigation(&url("https://poki.com/")));
        assert!(!controller.is_enabled());
    }

    #[test]
    fn profile_values_are_sanitized() {
        let profile = GameModeProfile {
            ram_limit_mb: Some(10),
            cpu_limit_percent: Some(0),
            network_limit_kbps: Some(1),
            ..GameModeProfile::default()
        }
        .sanitized();

        assert_eq!(profile.ram_limit_mb, Some(256));
        assert_eq!(profile.cpu_limit_percent, Some(1));
        assert_eq!(profile.network_limit_kbps, Some(16));
    }
}
