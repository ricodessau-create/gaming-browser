use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LicenseState {
    NotConfigured,
    Valid,
    Expired,
    Invalid,
}

/// Gaming tier controls which gaming features are unlocked. The browser is
/// fully usable on `Free`; higher tiers add convenience features. This is
/// the licensing layer's only opinion about gaming — it does NOT enforce
/// limits itself (the host gates features based on the active tier).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GamingTier {
    #[default]
    Free,
    Pro,
    Elite,
}

/// Stable string identifiers for gaming features that may be tier-gated.
/// The host compares these against the active tier to decide whether to
/// expose a control in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GamingFeature {
    GameModeToggle,
    PerformanceProfiles,
    AutoGameMode,
    HotTabKiller,
    GamingSidebar,
    ShieldPerSiteOverride,
}

impl GamingTier {
    /// Returns true if the given feature is unlocked at this tier.
    pub fn enables(self, feature: GamingFeature) -> bool {
        match (self, feature) {
            // Free tier: the essentials. Game Mode toggle + basic profile
            // selection + per-site shield override are always available
            // because the product target lists privacy and basic
            // performance controls as defaults, not premium features.
            (GamingTier::Free, GamingFeature::GameModeToggle) => true,
            (GamingTier::Free, GamingFeature::PerformanceProfiles) => true,
            (GamingTier::Free, GamingFeature::ShieldPerSiteOverride) => true,
            (GamingTier::Free, _) => false,

            // Pro tier: adds auto game-mode + Hot Tab Killer.
            (GamingTier::Pro, GamingFeature::AutoGameMode) => true,
            (GamingTier::Pro, GamingFeature::HotTabKiller) => true,
            (GamingTier::Pro, GamingFeature::GameModeToggle) => true,
            (GamingTier::Pro, GamingFeature::PerformanceProfiles) => true,
            (GamingTier::Pro, GamingFeature::ShieldPerSiteOverride) => true,
            (GamingTier::Pro, _) => false,

            // Elite tier: everything.
            (GamingTier::Elite, _) => true,
        }
    }
}

/// Licensing remains local-first until a concrete, privacy-reviewed licensing service is selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseStatus {
    pub state: LicenseState,
    pub product_tier: Option<String>,
    /// Active gaming tier. Defaults to `Free` when no license is configured
    /// so the browser stays usable.
    pub gaming_tier: GamingTier,
}

impl Default for LicenseStatus {
    fn default() -> Self {
        Self {
            state: LicenseState::NotConfigured,
            product_tier: None,
            gaming_tier: GamingTier::Free,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_tier_unlocks_essentials_only() {
        let tier = GamingTier::Free;
        assert!(tier.enables(GamingFeature::GameModeToggle));
        assert!(tier.enables(GamingFeature::PerformanceProfiles));
        assert!(tier.enables(GamingFeature::ShieldPerSiteOverride));
        assert!(!tier.enables(GamingFeature::AutoGameMode));
        assert!(!tier.enables(GamingFeature::HotTabKiller));
        assert!(!tier.enables(GamingFeature::GamingSidebar));
    }

    #[test]
    fn pro_tier_adds_auto_mode_and_hot_tab_killer() {
        let tier = GamingTier::Pro;
        assert!(tier.enables(GamingFeature::AutoGameMode));
        assert!(tier.enables(GamingFeature::HotTabKiller));
        assert!(tier.enables(GamingFeature::GameModeToggle));
        assert!(!tier.enables(GamingFeature::GamingSidebar));
    }

    #[test]
    fn elite_tier_unlocks_everything() {
        let tier = GamingTier::Elite;
        for feature in [
            GamingFeature::GameModeToggle,
            GamingFeature::PerformanceProfiles,
            GamingFeature::AutoGameMode,
            GamingFeature::HotTabKiller,
            GamingFeature::GamingSidebar,
            GamingFeature::ShieldPerSiteOverride,
        ] {
            assert!(tier.enables(feature), "elite should enable {feature:?}");
        }
    }

    #[test]
    fn default_license_status_is_free_tier() {
        let status = LicenseStatus::default();
        assert_eq!(status.state, LicenseState::NotConfigured);
        assert_eq!(status.gaming_tier, GamingTier::Free);
        assert!(status.product_tier.is_none());
    }
}
