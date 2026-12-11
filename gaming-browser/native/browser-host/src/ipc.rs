//! IPC server skeleton for the native browser host.
//!
//! This module is the native side of the UI <-> host boundary. The UI
//! (React) talks to the host through `ipc.ts`, which calls
//! `window.andromedaHost.postMessage(json)` for commands and registers
//! `onEvent(callback)` for events. The CEF integration will bridge those
//! calls to this module via a JavaScript binding.
//!
//! Until CEF is wired up, this module provides the typed entry points the
//! host will call: `handle_command` applies a `HostCommand` to the host's
//! `BrowserState`, and `HostEventEmitter` is the channel the host uses to
//! push `HostEvent` messages back to the UI.
//!
//! The module is intentionally transport-agnostic: it does not know
//! whether commands arrive over a CEF message router, a stdin pipe, or
//! a WebSocket. The CEF adapter will wire the transport; this module owns the
//! schema validation and the BrowserState mutation.

use browser_core::{BrowserState, NetworkProfileKind, ShieldSettings as CoreShieldSettings};
use ipc_contract::{HostCommand, IpcValidationError};
use resource_manager::PerformanceProfile;

/// Errors that can occur while applying a host command to the BrowserState.
#[derive(Debug, thiserror::Error)]
pub enum HostCommandError {
    #[error("Tab wurde nicht gefunden")]
    TabNotFound,
    #[error("IPC validation error: {0}")]
    Ipc(#[from] IpcValidationError),
}

/// Map an ipc-contract PerformanceProfileKind to the resource-manager enum.
fn map_profile(kind: ipc_contract::PerformanceProfileKind) -> PerformanceProfile {
    match kind {
        ipc_contract::PerformanceProfileKind::LowEnd => PerformanceProfile::LowEnd,
        ipc_contract::PerformanceProfileKind::Balanced => PerformanceProfile::Balanced,
        ipc_contract::PerformanceProfileKind::HighEnd => PerformanceProfile::HighEnd,
    }
}

/// Map an ipc-contract NetworkProfileKind to the browser-core enum.
fn map_network_profile(kind: ipc_contract::NetworkProfileKind) -> NetworkProfileKind {
    match kind {
        ipc_contract::NetworkProfileKind::GamingPriority => NetworkProfileKind::GamingPriority,
        ipc_contract::NetworkProfileKind::Balanced => NetworkProfileKind::Balanced,
        ipc_contract::NetworkProfileKind::Unlimited => NetworkProfileKind::Unlimited,
    }
}

/// Map ipc-contract ShieldSettings to the browser-core type.
fn map_shields(shields: &ipc_contract::ShieldSettings) -> CoreShieldSettings {
    CoreShieldSettings {
        block_ads: shields.block_ads,
        block_trackers: shields.block_trackers,
        enforce_https: shields.enforce_https,
        block_fingerprinting: shields.block_fingerprinting,
    }
}

/// Apply a `HostCommand` to the host's `BrowserState`.
///
/// This is the single mutation entry point the CEF adapter calls when a
/// command arrives from the UI. The state mutation mirrors the UI's local
/// state so the host and the UI stay in sync; the host then drives the
/// real CEF browser (renderer throttling, tab pause, etc.) based on the
/// updated state.
pub fn handle_command(
    state: &mut BrowserState,
    command: HostCommand,
) -> Result<(), HostCommandError> {
    match command {
        HostCommand::CreateTab { url } => {
            state.create_tab(url);
        }
        HostCommand::CloseTab { tab_id } => {
            state.close_tab(tab_id).map_err(|_| HostCommandError::TabNotFound)?;
        }
        HostCommand::ActivateTab { tab_id } => {
            state.activate_tab(tab_id).map_err(|_| HostCommandError::TabNotFound)?;
        }
        HostCommand::Navigate { tab_id, url } => {
            state.navigate(tab_id, url).map_err(|_| HostCommandError::TabNotFound)?;
        }
        HostCommand::SetGameMode { enabled } => {
            state.set_game_mode(enabled);
        }
        HostCommand::SetPerformanceProfile { profile } => {
            state.set_performance_profile(map_profile(profile));
        }
        HostCommand::SetCpuLimit { cores } => {
            state.set_cpu_limit_override(cores);
        }
        HostCommand::SetRamLimit { bytes } => {
            state.set_ram_limit_override(bytes);
        }
        HostCommand::SetBandwidthLimit { bytes_per_second } => {
            state.set_bandwidth_limit_override(bytes_per_second);
        }
        HostCommand::SetNetworkProfile { profile } => {
            state.set_network_profile(map_network_profile(profile));
        }
        HostCommand::SetEmergencyMode { enabled } => {
            state.set_emergency_mode(enabled);
        }
        HostCommand::SetAutoGameMode { enabled } => {
            state.set_auto_game_mode(enabled);
        }
        HostCommand::SetShieldSettingsForActiveTab { settings } => {
            if let Some(active_id) = state.active_tab_id {
                state
                    .set_shield_settings(active_id, map_shields(&settings))
                    .map_err(|_| HostCommandError::TabNotFound)?;
            }
        }
        HostCommand::PauseTab { tab_id } => {
            state.pause_tab(tab_id).map_err(|_| HostCommandError::TabNotFound)?;
        }
        HostCommand::UnloadTab { tab_id } => {
            state.unload_tab(tab_id).map_err(|_| HostCommandError::TabNotFound)?;
        }
        HostCommand::RestoreTab { tab_id } => {
            state.restore_unloaded_tab(tab_id).map_err(|_| HostCommandError::TabNotFound)?;
        }
        HostCommand::SetGamingSidebar { panels } => {
            let core_panels = panels
                .iter()
                .map(|p| browser_core::GamingSidebarPanel {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    url: p.url.clone(),
                    icon_kind: p.icon_kind.clone(),
                })
                .collect();
            state.set_gaming_sidebar(core_panels);
        }
        HostCommand::OpenSidebarPanel { panel_id: _ } => {
            // The host opens the panel in a narrow CEF webview pinned to the
            // right. Until the sidebar webview integration is implemented
            // this is a no-op; the UI already navigates the active tab as a
            // fallback.
        }
    }
    Ok(())
}

/// Trait the CEF adapter implements to push `HostEvent` messages to the UI.
pub trait HostEventEmitter {
    fn emit(&self, event: ipc_contract::HostEvent);
}

/// Decode a raw JSON command envelope and apply it to the BrowserState.
/// Convenience wrapper around `ipc_contract::decode_command` +
/// `handle_command` for the CEF adapter's message router.
pub fn decode_and_apply(
    state: &mut BrowserState,
    input: &[u8],
    max_bytes: usize,
) -> Result<(), HostCommandError> {
    let envelope = ipc_contract::decode_command(input, max_bytes)?;
    handle_command(state, envelope.payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn fresh_state() -> BrowserState {
        BrowserState::default()
    }

    #[test]
    fn set_game_mode_command_toggles_state() {
        let mut state = fresh_state();
        handle_command(&mut state, HostCommand::SetGameMode { enabled: true }).unwrap();
        assert!(state.game_mode_enabled);
    }

    #[test]
    fn set_performance_profile_maps_kind_to_enum() {
        let mut state = fresh_state();
        handle_command(
            &mut state,
            HostCommand::SetPerformanceProfile {
                profile: ipc_contract::PerformanceProfileKind::LowEnd,
            },
        )
        .unwrap();
        assert_eq!(state.performance_profile, PerformanceProfile::LowEnd);
    }

    #[test]
    fn set_cpu_ram_bandwidth_overrides_round_trip() {
        let mut state = fresh_state();
        handle_command(&mut state, HostCommand::SetCpuLimit { cores: Some(2) }).unwrap();
        handle_command(
            &mut state,
            HostCommand::SetRamLimit {
                bytes: Some(2 * 1024 * 1024 * 1024),
            },
        )
        .unwrap();
        handle_command(
            &mut state,
            HostCommand::SetBandwidthLimit {
                bytes_per_second: Some(500_000),
            },
        )
        .unwrap();
        assert_eq!(state.cpu_core_limit_override, Some(2));
        assert_eq!(state.ram_bytes_limit_override, Some(2 * 1024 * 1024 * 1024));
        assert_eq!(state.bandwidth_bytes_per_second_override, Some(500_000));
    }

    #[test]
    fn set_network_profile_maps_kind_to_core_enum() {
        let mut state = fresh_state();
        handle_command(
            &mut state,
            HostCommand::SetNetworkProfile {
                profile: ipc_contract::NetworkProfileKind::Balanced,
            },
        )
        .unwrap();
        assert_eq!(state.network_profile, NetworkProfileKind::Balanced);
    }

    #[test]
    fn set_emergency_and_auto_game_mode_toggles() {
        let mut state = fresh_state();
        handle_command(&mut state, HostCommand::SetEmergencyMode { enabled: true }).unwrap();
        handle_command(&mut state, HostCommand::SetAutoGameMode { enabled: true }).unwrap();
        assert!(state.emergency_mode);
        assert!(state.auto_game_mode_enabled);
    }

    #[test]
    fn set_shield_settings_for_active_tab_applies_to_active_tab() {
        let mut state = fresh_state();
        let new_id = state.create_tab("https://example.com".into());
        let disabled = ipc_contract::ShieldSettings {
            block_ads: false,
            block_trackers: false,
            enforce_https: false,
            block_fingerprinting: false,
        };
        handle_command(
            &mut state,
            HostCommand::SetShieldSettingsForActiveTab { settings: disabled },
        )
        .unwrap();
        let tab = state.tabs.iter().find(|t| t.id == new_id).unwrap();
        assert!(!tab.shield_settings.block_ads);
    }

    #[test]
    fn pause_unload_restore_round_trip() {
        let mut state = fresh_state();
        let tab_id = state.tabs[0].id;

        handle_command(&mut state, HostCommand::PauseTab { tab_id }).unwrap();
        assert!(state.tabs[0].is_paused);

        handle_command(&mut state, HostCommand::RestoreTab { tab_id }).unwrap();
        assert!(!state.tabs[0].is_paused);

        handle_command(&mut state, HostCommand::UnloadTab { tab_id }).unwrap();
        assert!(state.tabs[0].is_unloaded);

        handle_command(&mut state, HostCommand::RestoreTab { tab_id }).unwrap();
        assert!(!state.tabs[0].is_unloaded);
    }

    #[test]
    fn unknown_tab_returns_tab_not_found() {
        let mut state = fresh_state();
        let unknown = Uuid::new_v4();
        let result = handle_command(&mut state, HostCommand::PauseTab { tab_id: unknown });
        assert!(matches!(result, Err(HostCommandError::TabNotFound)));
    }

    #[test]
    fn set_gaming_sidebar_maps_panels() {
        let mut state = fresh_state();
        let panels = vec![ipc_contract::GamingSidebarPanel {
            id: "discord".into(),
            name: "Discord".into(),
            url: "https://discord.com/app".into(),
            icon_kind: "discord".into(),
        }];
        handle_command(&mut state, HostCommand::SetGamingSidebar { panels }).unwrap();
        assert_eq!(state.gaming_sidebar_panels.len(), 1);
        assert_eq!(state.gaming_sidebar_panels[0].id, "discord");
    }

    #[test]
    fn decode_and_apply_round_trips_a_set_game_mode_command() {
        let mut state = fresh_state();
        let envelope = ipc_contract::IpcEnvelope {
            protocol_version: ipc_contract::IPC_PROTOCOL_VERSION,
            request_id: Uuid::new_v4(),
            payload: HostCommand::SetGameMode { enabled: true },
        };
        let bytes = ipc_contract::encode_command(&envelope).unwrap();
        decode_and_apply(&mut state, &bytes, 4096).unwrap();
        assert!(state.game_mode_enabled);
    }
}
