use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const IPC_PROTOCOL_VERSION: u16 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum HostCommand {
    CreateTab { url: String },
    CloseTab { tab_id: Uuid },
    ActivateTab { tab_id: Uuid },
    Navigate { tab_id: Uuid, url: String },
    SetGameMode { enabled: bool },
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
}
