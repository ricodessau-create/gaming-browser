use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Per-tab/site shield settings, persisted across sessions so the user's
/// per-site privacy preferences survive a browser restart. Mirrors
/// `browser_core::ShieldSettings` and `ipc_contract::ShieldSettings`; the
/// host translates at the boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionShieldSettings {
    pub block_ads: bool,
    pub block_trackers: bool,
    pub enforce_https: bool,
    pub block_fingerprinting: bool,
}

impl Default for SessionShieldSettings {
    fn default() -> Self {
        Self::full()
    }
}

impl SessionShieldSettings {
    pub fn full() -> Self {
        Self {
            block_ads: true,
            block_trackers: true,
            enforce_https: true,
            block_fingerprinting: true,
        }
    }
}

/// Persisted gaming sidebar panel. Mirrors `browser_core::GamingSidebarPanel`
/// and `ipc_contract::GamingSidebarPanel`; the host translates at the
/// boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSidebarPanel {
    pub id: String,
    pub name: String,
    pub url: String,
    pub icon_kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTab {
    pub id: Uuid,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    /// Persisted shield settings for this tab's host (best-effort: the
    /// host re-applies them on the new tab's URL after restore).
    pub shield_settings: SessionShieldSettings,
    /// True if the tab was paused via the Hot Tab Killer when the session
    /// was saved. The host may restore it in a paused state if the user
    /// chose to persist that.
    pub was_paused: bool,
    /// True if the tab was unloaded under memory pressure when the session
    /// was saved. The host restores it in an unloaded state and reloads
    /// the URL on first activation.
    pub was_unloaded: bool,
}

impl SessionTab {
    /// Convenience constructor for the common case: a live tab that should
    /// be restored as active and loaded.
    pub fn new(id: Uuid, url: String, title: String, pinned: bool) -> Self {
        Self {
            id,
            url,
            title,
            pinned,
            shield_settings: SessionShieldSettings::default(),
            was_paused: false,
            was_unloaded: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BrowserSession {
    pub tabs: Vec<SessionTab>,
    pub active_tab_id: Option<Uuid>,
    /// Persisted gaming sidebar configuration. Empty when the user has not
    /// added any panels.
    pub gaming_sidebar_panels: Vec<SessionSidebarPanel>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_session_is_empty() {
        let session = BrowserSession::default();
        assert!(session.tabs.is_empty());
        assert!(session.active_tab_id.is_none());
        assert!(session.gaming_sidebar_panels.is_empty());
    }

    #[test]
    fn new_session_tab_defaults_to_full_shields_and_live_state() {
        let id = Uuid::new_v4();
        let tab = SessionTab::new(id, "https://example.com".into(), "Example".into(), false);
        assert_eq!(tab.shield_settings, SessionShieldSettings::full());
        assert!(!tab.was_paused);
        assert!(!tab.was_unloaded);
        assert!(!tab.pinned);
    }

    #[test]
    fn session_round_trips_with_sidebar_panels_through_serde() {
        let session = BrowserSession {
            tabs: vec![SessionTab::new(
                Uuid::new_v4(),
                "https://example.com".into(),
                "Example".into(),
                true,
            )],
            active_tab_id: None,
            gaming_sidebar_panels: vec![SessionSidebarPanel {
                id: "discord".into(),
                name: "Discord".into(),
                url: "https://discord.com/app".into(),
                icon_kind: "discord".into(),
            }],
        };
        let json = serde_json::to_string(&session).expect("serialize");
        let restored: BrowserSession = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(session, restored);
        assert_eq!(restored.gaming_sidebar_panels.len(), 1);
        assert_eq!(restored.tabs[0].pinned, true);
    }
}
