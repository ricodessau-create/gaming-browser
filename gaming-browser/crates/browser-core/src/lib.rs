pub mod shield_integration;

use resource_manager::PerformanceProfile;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavigationState {
    Idle,
    Loading,
    Loaded,
    Failed,
}

/// Per-tab/site shield settings (Brave-style). All flags default to `true`
/// because the product target requires privacy and security enabled by
/// default. Mirrors `ipc_contract::ShieldSettings`; the host translates at
/// the IPC boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShieldSettings {
    pub block_ads: bool,
    pub block_trackers: bool,
    pub enforce_https: bool,
    pub block_fingerprinting: bool,
}

impl Default for ShieldSettings {
    fn default() -> Self {
        Self::full()
    }
}

impl ShieldSettings {
    pub fn full() -> Self {
        Self {
            block_ads: true,
            block_trackers: true,
            enforce_https: true,
            block_fingerprinting: true,
        }
    }

    pub fn disabled() -> Self {
        Self {
            block_ads: false,
            block_trackers: false,
            enforce_https: false,
            block_fingerprinting: false,
        }
    }
}

/// Network profile kind for the browser-wide Game Mode network policy.
/// Mirrors `network_engine::NetworkProfile` and `ipc_contract::NetworkProfileKind`;
/// the host maps between them when applying the policy. Defined locally so
/// this crate stays standalone except for the resource-manager dependency
/// it already needs for `PerformanceProfile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NetworkProfileKind {
    #[default]
    GamingPriority,
    Balanced,
    Unlimited,
}

/// A panel entry for the gaming sidebar (Opera GX-style). Mirrors
/// `ipc_contract::GamingSidebarPanel`; the host translates at the IPC
/// boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamingSidebarPanel {
    pub id: String,
    pub name: String,
    pub url: String,
    /// Stable identifier for the panel icon (e.g. "discord", "twitch",
    /// "youtube_music"). Unknown values fall back to a generic globe icon
    /// in the UI.
    pub icon_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserTab {
    pub id: Uuid,
    pub title: String,
    pub url: String,
    pub is_active: bool,
    pub is_pinned: bool,
    pub is_muted: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub navigation_state: NavigationState,

    // === Gaming-aware fields ==================================================
    //
    // Per-tab resource metrics + LRU stamp + protection flags. The host
    // fills these from real CEF signals once the engine is integrated;
    // until then they are mock-driven by the UI.
    pub shield_settings: ShieldSettings,
    /// Host-supplied monotonic counter for LRU; lower = older.
    pub last_used_ticks: u64,
    /// 0..=100. Clamped by the host before reporting.
    pub cpu_percent: u16,
    pub ram_bytes: u64,
    /// Hot Tab Killer (Opera GX): user explicitly paused the tab. The host
    /// stops the underlying renderer but keeps the tab entry so it can be
    /// restored. Different from `is_unloaded`, which is automatic under
    /// memory pressure (Firefox-style).
    pub is_paused: bool,
    /// Tab was discarded under memory pressure (Firefox-style). The tab
    /// entry is kept; restoring reloads the URL.
    pub is_unloaded: bool,
}

impl BrowserTab {
    pub fn new(url: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: "Neuer Tab".to_string(),
            url,
            is_active: false,
            is_pinned: false,
            is_muted: false,
            can_go_back: false,
            can_go_forward: false,
            navigation_state: NavigationState::Idle,
            shield_settings: ShieldSettings::default(),
            last_used_ticks: 0,
            cpu_percent: 0,
            ram_bytes: 0,
            is_paused: false,
            is_unloaded: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserState {
    pub tabs: Vec<BrowserTab>,
    pub active_tab_id: Option<Uuid>,
    pub game_mode_enabled: bool,

    // === Gaming-aware browser-wide state ======================================
    //
    // `performance_profile` selects LowEnd/Balanced/HighEnd background tab
    // behaviour. `cpu_core_limit_override` / `ram_bytes_limit_override` /
    // `bandwidth_bytes_per_second_override` are user-set caps that replace
    // the profile default when `Some`; `None` keeps the profile default.
    pub performance_profile: PerformanceProfile,
    pub cpu_core_limit_override: Option<u32>,
    pub ram_bytes_limit_override: Option<u64>,
    pub bandwidth_bytes_per_second_override: Option<u64>,
    pub network_profile: NetworkProfileKind,
    /// One-click emergency mode (Opera GX-style): aggressively unload
    /// non-protected background tabs but never silently discard media.
    pub emergency_mode: bool,
    /// Auto game-mode (custom): when true, the host turns on Game Mode
    /// automatically whenever a known game is detected.
    pub auto_game_mode_enabled: bool,
    /// Last game id detected by the game-engine, or `None` when no known
    /// game is running. The host updates this on every detection cycle.
    pub matched_game_id: Option<String>,
    /// Configured gaming sidebar panels (Opera GX-style).
    pub gaming_sidebar_panels: Vec<GamingSidebarPanel>,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            tabs: vec![BrowserTab::new("andromeda://start".to_string())],
            active_tab_id: None,
            game_mode_enabled: false,
            performance_profile: PerformanceProfile::Balanced,
            cpu_core_limit_override: None,
            ram_bytes_limit_override: None,
            bandwidth_bytes_per_second_override: None,
            network_profile: NetworkProfileKind::GamingPriority,
            emergency_mode: false,
            auto_game_mode_enabled: false,
            matched_game_id: None,
            gaming_sidebar_panels: Vec::new(),
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BrowserCoreError {
    #[error("Tab wurde nicht gefunden")]
    TabNotFound,

    #[error("Es ist kein aktiver Tab vorhanden")]
    NoActiveTab,

    #[error("Die Browser-Sitzung enthält keine Tabs")]
    EmptySession,
}

impl BrowserState {
    pub fn create_tab(&mut self, url: String) -> Uuid {
        let mut tab = BrowserTab::new(url);
        tab.is_active = true;

        for existing_tab in &mut self.tabs {
            existing_tab.is_active = false;
        }

        let id = tab.id;
        self.tabs.push(tab);
        self.active_tab_id = Some(id);

        id
    }

    pub fn close_tab(&mut self, tab_id: Uuid) -> Result<(), BrowserCoreError> {
        let position = self
            .tabs
            .iter()
            .position(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)?;

        self.tabs.remove(position);

        if self.active_tab_id == Some(tab_id) {
            self.active_tab_id = self.tabs.last().map(|tab| tab.id);

            for tab in &mut self.tabs {
                tab.is_active = Some(tab.id) == self.active_tab_id;
            }
        }

        if self.tabs.is_empty() {
            let mut tab = BrowserTab::new("andromeda://start".to_string());
            tab.is_active = true;
            self.active_tab_id = Some(tab.id);
            self.tabs.push(tab);
        }

        Ok(())
    }

    pub fn activate_tab(&mut self, tab_id: Uuid) -> Result<(), BrowserCoreError> {
        if !self.tabs.iter().any(|tab| tab.id == tab_id) {
            return Err(BrowserCoreError::TabNotFound);
        }

        for tab in &mut self.tabs {
            tab.is_active = tab.id == tab_id;
        }

        self.active_tab_id = Some(tab_id);

        Ok(())
    }

    pub fn navigate(&mut self, tab_id: Uuid, url: String) -> Result<(), BrowserCoreError> {
        let tab = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)?;

        tab.url = url;
        tab.navigation_state = NavigationState::Loading;

        Ok(())
    }

    pub fn set_game_mode(&mut self, enabled: bool) {
        self.game_mode_enabled = enabled;
    }

    pub fn active_tab(&self) -> Result<&BrowserTab, BrowserCoreError> {
        let active_id = self.active_tab_id.ok_or(BrowserCoreError::NoActiveTab)?;

        self.tabs
            .iter()
            .find(|tab| tab.id == active_id)
            .ok_or(BrowserCoreError::TabNotFound)
    }

    // === Gaming-aware mutations ===============================================

    pub fn set_performance_profile(&mut self, profile: PerformanceProfile) {
        self.performance_profile = profile;
    }

    pub fn set_cpu_limit_override(&mut self, cores: Option<u32>) {
        self.cpu_core_limit_override = cores;
    }

    pub fn set_ram_limit_override(&mut self, bytes: Option<u64>) {
        self.ram_bytes_limit_override = bytes;
    }

    pub fn set_bandwidth_limit_override(&mut self, bytes_per_second: Option<u64>) {
        self.bandwidth_bytes_per_second_override = bytes_per_second;
    }

    pub fn set_network_profile(&mut self, profile: NetworkProfileKind) {
        self.network_profile = profile;
    }

    pub fn set_emergency_mode(&mut self, enabled: bool) {
        self.emergency_mode = enabled;
    }

    pub fn set_auto_game_mode(&mut self, enabled: bool) {
        self.auto_game_mode_enabled = enabled;
    }

    pub fn set_matched_game(&mut self, game_id: Option<String>) {
        self.matched_game_id = game_id;
    }

    pub fn set_gaming_sidebar(&mut self, panels: Vec<GamingSidebarPanel>) {
        self.gaming_sidebar_panels = panels;
    }

    pub fn set_shield_settings(
        &mut self,
        tab_id: Uuid,
        settings: ShieldSettings,
    ) -> Result<(), BrowserCoreError> {
        let tab = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)?;
        tab.shield_settings = settings;
        Ok(())
    }

    /// Hot Tab Killer (Opera GX): pause a tab's renderer. The tab entry is
    /// kept so the user can restore it. Does nothing if the tab is already
    /// paused.
    pub fn pause_tab(&mut self, tab_id: Uuid) -> Result<(), BrowserCoreError> {
        let tab = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)?;
        tab.is_paused = true;
        Ok(())
    }

    /// Restore a tab previously paused via the Hot Tab Killer.
    pub fn resume_tab(&mut self, tab_id: Uuid) -> Result<(), BrowserCoreError> {
        let tab = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)?;
        tab.is_paused = false;
        Ok(())
    }

    /// Firefox-style: discard a tab's renderer under memory pressure. The
    /// tab entry is kept so the user can restore it (the host reloads the
    /// URL on restore).
    pub fn unload_tab(&mut self, tab_id: Uuid) -> Result<(), BrowserCoreError> {
        let tab = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)?;
        tab.is_unloaded = true;
        tab.cpu_percent = 0;
        tab.ram_bytes = 0;
        Ok(())
    }

    /// Restore a tab previously discarded under memory pressure.
    pub fn restore_unloaded_tab(&mut self, tab_id: Uuid) -> Result<(), BrowserCoreError> {
        let tab = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)?;
        tab.is_unloaded = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_state() -> BrowserState {
        BrowserState::default()
    }

    #[test]
    fn default_state_starts_with_one_unloaded_start_tab() {
        let state = fresh_state();
        assert_eq!(state.tabs.len(), 1);
        assert_eq!(state.tabs[0].url, "andromeda://start");
        assert_eq!(state.performance_profile, PerformanceProfile::Balanced);
        assert_eq!(state.network_profile, NetworkProfileKind::GamingPriority);
        assert!(!state.game_mode_enabled);
        assert!(!state.emergency_mode);
        assert!(!state.auto_game_mode_enabled);
        assert!(state.matched_game_id.is_none());
        assert!(state.gaming_sidebar_panels.is_empty());
        assert_eq!(state.tabs[0].shield_settings, ShieldSettings::full());
    }

    #[test]
    fn new_tab_has_full_shield_protection_by_default() {
        let tab = BrowserTab::new("https://example.com".into());
        assert_eq!(tab.shield_settings, ShieldSettings::full());
        assert!(!tab.is_paused);
        assert!(!tab.is_unloaded);
        assert_eq!(tab.cpu_percent, 0);
        assert_eq!(tab.ram_bytes, 0);
    }

    #[test]
    fn set_performance_profile_updates_state() {
        let mut state = fresh_state();
        state.set_performance_profile(PerformanceProfile::LowEnd);
        assert_eq!(state.performance_profile, PerformanceProfile::LowEnd);
    }

    #[test]
    fn set_cpu_ram_bandwidth_overrides_round_trip() {
        let mut state = fresh_state();
        state.set_cpu_limit_override(Some(2));
        state.set_ram_limit_override(Some(2 * 1024 * 1024 * 1024));
        state.set_bandwidth_limit_override(Some(500_000));
        assert_eq!(state.cpu_core_limit_override, Some(2));
        assert_eq!(state.ram_bytes_limit_override, Some(2 * 1024 * 1024 * 1024));
        assert_eq!(state.bandwidth_bytes_per_second_override, Some(500_000));

        // Clearing overrides sets them back to None.
        state.set_cpu_limit_override(None);
        state.set_ram_limit_override(None);
        state.set_bandwidth_limit_override(None);
        assert!(state.cpu_core_limit_override.is_none());
        assert!(state.ram_bytes_limit_override.is_none());
        assert!(state.bandwidth_bytes_per_second_override.is_none());
    }

    #[test]
    fn set_emergency_mode_toggles_state() {
        let mut state = fresh_state();
        state.set_emergency_mode(true);
        assert!(state.emergency_mode);
        state.set_emergency_mode(false);
        assert!(!state.emergency_mode);
    }

    #[test]
    fn set_auto_game_mode_toggles_state() {
        let mut state = fresh_state();
        state.set_auto_game_mode(true);
        assert!(state.auto_game_mode_enabled);
    }

    #[test]
    fn set_matched_game_round_trips() {
        let mut state = fresh_state();
        state.set_matched_game(Some("valorant".into()));
        assert_eq!(state.matched_game_id.as_deref(), Some("valorant"));
        state.set_matched_game(None);
        assert!(state.matched_game_id.is_none());
    }

    #[test]
    fn set_gaming_sidebar_replaces_panels() {
        let mut state = fresh_state();
        let panels = vec![
            GamingSidebarPanel {
                id: "discord".into(),
                name: "Discord".into(),
                url: "https://discord.com/app".into(),
                icon_kind: "discord".into(),
            },
            GamingSidebarPanel {
                id: "twitch".into(),
                name: "Twitch".into(),
                url: "https://twitch.tv".into(),
                icon_kind: "twitch".into(),
            },
        ];
        state.set_gaming_sidebar(panels);
        assert_eq!(state.gaming_sidebar_panels.len(), 2);
        assert_eq!(state.gaming_sidebar_panels[0].id, "discord");
        assert_eq!(state.gaming_sidebar_panels[1].icon_kind, "twitch");

        // Replacing with an empty list clears the sidebar.
        state.set_gaming_sidebar(Vec::new());
        assert!(state.gaming_sidebar_panels.is_empty());
    }

    #[test]
    fn set_shield_settings_updates_only_target_tab() {
        let mut state = fresh_state();
        state.create_tab("https://example.com".into());
        let second_id = state.active_tab_id.unwrap();

        // The first tab keeps its full shield protection.
        assert_eq!(state.tabs[0].shield_settings, ShieldSettings::full());

        state
            .set_shield_settings(second_id, ShieldSettings::disabled())
            .unwrap();
        assert_eq!(
            state
                .tabs
                .iter()
                .find(|t| t.id == second_id)
                .unwrap()
                .shield_settings,
            ShieldSettings::disabled()
        );
        // The first tab is unaffected.
        assert_eq!(state.tabs[0].shield_settings, ShieldSettings::full());

        // Unknown tab id returns TabNotFound.
        let unknown_id = Uuid::new_v4();
        assert_eq!(
            state.set_shield_settings(unknown_id, ShieldSettings::full()),
            Err(BrowserCoreError::TabNotFound)
        );
    }

    #[test]
    fn pause_and_resume_tab_round_trip() {
        let mut state = fresh_state();
        let tab_id = state.tabs[0].id;

        state.pause_tab(tab_id).unwrap();
        assert!(state.tabs[0].is_paused);

        state.resume_tab(tab_id).unwrap();
        assert!(!state.tabs[0].is_paused);
    }

    #[test]
    fn unload_and_restore_tab_resets_resource_metrics() {
        let mut state = fresh_state();
        let tab_id = state.tabs[0].id;
        state.tabs[0].cpu_percent = 35;
        state.tabs[0].ram_bytes = 800 * 1024 * 1024;

        state.unload_tab(tab_id).unwrap();
        let tab = state.tabs.iter().find(|t| t.id == tab_id).unwrap();
        assert!(tab.is_unloaded);
        assert_eq!(tab.cpu_percent, 0);
        assert_eq!(tab.ram_bytes, 0);

        state.restore_unloaded_tab(tab_id).unwrap();
        let tab = state.tabs.iter().find(|t| t.id == tab_id).unwrap();
        assert!(!tab.is_unloaded);
    }

    #[test]
    fn pause_tab_unknown_id_returns_tab_not_found() {
        let mut state = fresh_state();
        let unknown = Uuid::new_v4();
        assert_eq!(
            state.pause_tab(unknown).unwrap_err(),
            BrowserCoreError::TabNotFound
        );
    }

    #[test]
    fn existing_navigation_and_tab_apis_still_work() {
        let mut state = fresh_state();
        let id = state.create_tab("https://example.com".into());
        assert_eq!(state.active_tab_id, Some(id));
        state.activate_tab(state.tabs[0].id).unwrap();
        assert!(state.tabs[0].is_active);
        assert!(!state.tabs.iter().find(|t| t.id == id).unwrap().is_active);
        state.set_game_mode(true);
        assert!(state.game_mode_enabled);
    }
}
