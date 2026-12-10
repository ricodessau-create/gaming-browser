use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const IPC_PROTOCOL_VERSION: u16 = 1;

/// Performance profile kind, mirroring resource-manager::PerformanceProfile.
/// Defined locally so this crate stays standalone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceProfileKind {
    LowEnd,
    Balanced,
    HighEnd,
}

/// Network profile kind, mirroring network-engine::NetworkProfile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkProfileKind {
    GamingPriority,
    Balanced,
    Unlimited,
}

/// Per-tab/site shield settings (Brave-style). All flags default to `true`
/// because the product target requires privacy and security enabled by
/// default; the UI exposes per-site overrides.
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

/// A panel entry for the gaming sidebar (Opera GX-style). The URL is opened
/// in a narrow web panel pinned to the right side of the browser window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamingSidebarPanel {
    pub id: String,
    pub name: String,
    pub url: String,
    /// Stable identifier for the panel icon. The UI maps this to an icon
    /// asset; unknown values fall back to a generic globe icon.
    pub icon_kind: String,
}

/// Per-tab resource metric. Matches resource-manager::TabResourceSnapshot
/// at the IPC boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabResourceMetric {
    pub tab_id: Uuid,
    pub cpu_percent: u16,
    pub ram_bytes: u64,
    pub last_used_ticks: u64,
}

/// Snapshot of browser-wide + per-tab resource usage, pushed from the
/// native host to the UI for the resource monitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceSnapshot {
    pub total_cpu_percent: u16,
    pub total_ram_bytes: u64,
    pub tabs: Vec<TabResourceMetric>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum HostCommand {
    // Tab management
    CreateTab { url: String },
    CloseTab { tab_id: Uuid },
    ActivateTab { tab_id: Uuid },
    Navigate { tab_id: Uuid, url: String },
    SetGameMode { enabled: bool },

    // Gaming control (Opera GX Control + Firefox + auto)
    SetPerformanceProfile { profile: PerformanceProfileKind },
    SetCpuLimit { cores: Option<u32> },
    SetRamLimit { bytes: Option<u64> },
    SetBandwidthLimit { bytes_per_second: Option<u64> },
    SetNetworkProfile { profile: NetworkProfileKind },
    SetEmergencyMode { enabled: bool },
    SetAutoGameMode { enabled: bool },

    // Shields (Brave)
    SetShieldSettingsForActiveTab { settings: ShieldSettings },

    // Hot Tab Killer (Opera GX)
    PauseTab { tab_id: Uuid },
    UnloadTab { tab_id: Uuid },
    RestoreTab { tab_id: Uuid },

    // Gaming sidebar (Opera GX)
    SetGamingSidebar { panels: Vec<GamingSidebarPanel> },
    OpenSidebarPanel { panel_id: String },
}

/// Events pushed from the native host to the UI. Same envelope shape as
/// `HostCommand`. The host emits these whenever its state changes so the
/// UI can render live resource snapshots, game-detection results, etc.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum HostEvent {
    ResourceSnapshot {
        snapshot: ResourceSnapshot,
    },
    GameDetection {
        game_id: Option<String>,
    },
    TabUnloaded {
        tab_id: Uuid,
    },
    ShieldSettingsChanged {
        tab_id: Uuid,
        settings: ShieldSettings,
    },
    AutoGameModeTriggered {
        game_id: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcEnvelope<T> {
    pub protocol_version: u16,
    pub request_id: Uuid,
    pub payload: T,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum IpcValidationError {
    #[error("Unsupported IPC protocol version: {0}")]
    UnsupportedVersion(u16),
    #[error("IPC message exceeds the configured size limit")]
    MessageTooLarge,
    #[error("IPC message is invalid JSON")]
    InvalidJson,
}

pub fn decode_command(
    input: &[u8],
    max_bytes: usize,
) -> Result<IpcEnvelope<HostCommand>, IpcValidationError> {
    if input.len() > max_bytes {
        return Err(IpcValidationError::MessageTooLarge);
    }
    let envelope: IpcEnvelope<HostCommand> =
        serde_json::from_slice(input).map_err(|_| IpcValidationError::InvalidJson)?;
    if envelope.protocol_version != IPC_PROTOCOL_VERSION {
        return Err(IpcValidationError::UnsupportedVersion(
            envelope.protocol_version,
        ));
    }
    Ok(envelope)
}

/// Decode a `HostEvent` pushed from native to UI. Uses the same envelope
/// shape and validation rules as `decode_command`.
pub fn decode_event(
    input: &[u8],
    max_bytes: usize,
) -> Result<IpcEnvelope<HostEvent>, IpcValidationError> {
    if input.len() > max_bytes {
        return Err(IpcValidationError::MessageTooLarge);
    }
    let envelope: IpcEnvelope<HostEvent> =
        serde_json::from_slice(input).map_err(|_| IpcValidationError::InvalidJson)?;
    if envelope.protocol_version != IPC_PROTOCOL_VERSION {
        return Err(IpcValidationError::UnsupportedVersion(
            envelope.protocol_version,
        ));
    }
    Ok(envelope)
}

/// Encode a `HostCommand` envelope to JSON bytes, suitable for the UI to
/// send to the native host. The host's `decode_command` accepts the output
/// of this function unchanged.
pub fn encode_command(envelope: &IpcEnvelope<HostCommand>) -> Result<Vec<u8>, IpcValidationError> {
    serde_json::to_vec(envelope).map_err(|_| IpcValidationError::InvalidJson)
}

/// Encode a `HostEvent` envelope to JSON bytes, suitable for the native
/// host to push to the UI.
pub fn encode_event(envelope: &IpcEnvelope<HostEvent>) -> Result<Vec<u8>, IpcValidationError> {
    serde_json::to_vec(envelope).map_err(|_| IpcValidationError::InvalidJson)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_oversized_messages_before_parsing() {
        assert_eq!(
            decode_command(b"{}", 1).unwrap_err(),
            IpcValidationError::MessageTooLarge
        );
    }

    #[test]
    fn rejects_unknown_protocol_versions() {
        let raw = format!(
            r#"{{"protocol_version":9,"request_id":"{}","payload":{{"type":"set_game_mode","payload":{{"enabled":true}}}}}}"#,
            Uuid::nil()
        );
        assert_eq!(
            decode_command(raw.as_bytes(), 4096).unwrap_err(),
            IpcValidationError::UnsupportedVersion(9)
        );
    }

    #[test]
    fn shield_settings_default_is_full_protection() {
        assert_eq!(ShieldSettings::default(), ShieldSettings::full());
        assert_ne!(ShieldSettings::default(), ShieldSettings::disabled());
    }

    #[test]
    fn encode_then_decode_roundtrips_a_set_game_mode_command() {
        let original = IpcEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: Uuid::new_v4(),
            payload: HostCommand::SetGameMode { enabled: true },
        };
        let bytes = encode_command(&original).expect("encode");
        let decoded = decode_command(&bytes, 4096).expect("decode");
        assert_eq!(decoded.protocol_version, IPC_PROTOCOL_VERSION);
        assert_eq!(decoded.request_id, original.request_id);
        assert_eq!(decoded.payload, original.payload);
    }

    #[test]
    fn encode_then_decode_roundtrips_a_set_performance_profile_command() {
        let original = IpcEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: Uuid::new_v4(),
            payload: HostCommand::SetPerformanceProfile {
                profile: PerformanceProfileKind::LowEnd,
            },
        };
        let bytes = encode_command(&original).expect("encode");
        let decoded = decode_command(&bytes, 4096).expect("decode");
        assert_eq!(decoded.payload, original.payload);
    }

    #[test]
    fn encode_then_decode_roundtrips_a_resource_snapshot_event() {
        let original = IpcEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: Uuid::new_v4(),
            payload: HostEvent::ResourceSnapshot {
                snapshot: ResourceSnapshot {
                    total_cpu_percent: 35,
                    total_ram_bytes: 1_500_000_000,
                    tabs: Vec::new(),
                },
            },
        };
        let bytes = encode_event(&original).expect("encode");
        let decoded = decode_event(&bytes, 4096).expect("decode");
        assert_eq!(decoded.payload, original.payload);
    }

    #[test]
    fn encode_then_decode_roundtrips_a_gaming_sidebar_command() {
        let panels = vec![GamingSidebarPanel {
            id: "discord".into(),
            name: "Discord".into(),
            url: "https://discord.com/app".into(),
            icon_kind: "discord".into(),
        }];
        let original = IpcEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: Uuid::new_v4(),
            payload: HostCommand::SetGamingSidebar { panels },
        };
        let bytes = encode_command(&original).expect("encode");
        let decoded = decode_command(&bytes, 65536).expect("decode");
        assert_eq!(decoded.payload, original.payload);
    }

    #[test]
    fn shield_settings_roundtrips_through_ipc() {
        let original = IpcEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: Uuid::new_v4(),
            payload: HostCommand::SetShieldSettingsForActiveTab {
                settings: ShieldSettings::disabled(),
            },
        };
        let bytes = encode_command(&original).expect("encode");
        let decoded = decode_command(&bytes, 4096).expect("decode");
        match decoded.payload {
            HostCommand::SetShieldSettingsForActiveTab { settings } => {
                assert_eq!(settings, ShieldSettings::disabled());
            }
            _ => panic!("unexpected command variant"),
        }
    }

    #[test]
    fn decode_event_rejects_oversized_messages() {
        assert_eq!(
            decode_event(b"{}", 1).unwrap_err(),
            IpcValidationError::MessageTooLarge
        );
    }
}
