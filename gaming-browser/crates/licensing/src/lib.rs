use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LicenseState {
    NotConfigured,
    Valid,
    Expired,
    Invalid,
}

/// Licensing remains local-first until a concrete, privacy-reviewed licensing service is selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseStatus {
    pub state: LicenseState,
    pub product_tier: Option<String>,
}

impl Default for LicenseStatus {
    fn default() -> Self {
        Self {
            state: LicenseState::NotConfigured,
            product_tier: None,
        }
    }
}
