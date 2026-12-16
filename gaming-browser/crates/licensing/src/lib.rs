#![forbid(unsafe_code)]
//! Editionen und Feature-Freigaben.
//!
//! Bewusst ohne Schlüsselprüfung oder Netzwerk: Diese Crate beantwortet nur
//! „Darf diese Edition das Feature nutzen?". Eine echte Lizenzprüfung
//! (Schlüssel, Signatur, Server) wird später davor geschaltet.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Edition {
    #[default]
    Free,
    Pro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Feature {
    Shields,
    TabSleeping,
    GameMode,
    CustomGameProfiles,
    NetworkLimiter,
    FpsOverlay,
    SessionRestore,
}

impl Edition {
    pub fn allows(self, feature: Feature) -> bool {
        match self {
            Edition::Pro => true,
            Edition::Free => matches!(
                feature,
                Feature::Shields
                    | Feature::TabSleeping
                    | Feature::GameMode
                    | Feature::SessionRestore
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_edition_has_core_features_but_not_pro_extras() {
        assert!(Edition::Free.allows(Feature::Shields));
        assert!(Edition::Free.allows(Feature::GameMode));
        assert!(!Edition::Free.allows(Feature::NetworkLimiter));
        assert!(!Edition::Free.allows(Feature::CustomGameProfiles));
    }

    #[test]
    fn pro_edition_allows_everything() {
        for feature in [
            Feature::Shields,
            Feature::TabSleeping,
            Feature::GameMode,
            Feature::CustomGameProfiles,
            Feature::NetworkLimiter,
            Feature::FpsOverlay,
            Feature::SessionRestore,
        ] {
            assert!(Edition::Pro.allows(feature));
        }
    }
}
