#![forbid(unsafe_code)]
//! Sitzungen sichern und wiederherstellen (Firefox/Chrome „Tabs wiederherstellen").
//!
//! Gespeichert wird nur, was für die Wiederherstellung nötig ist: URL, Titel,
//! Pin-Status und Verlauf je Tab. Geschrieben wird atomar (Temp-Datei + Umbenennen).

use std::fs;
use std::io;
use std::path::Path;

use browser_core::{BrowserState, BrowserTab, NavigationState, START_PAGE};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const SNAPSHOT_VERSION: u32 = 1;

/// Grenzen gegen beschädigte oder manipulierte Sitzungsdateien.
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
const MAX_TABS: usize = 500;
const MAX_HISTORY_PER_TAB: usize = 200;

/// Nur Webadressen und interne Seiten sind als Verlaufseintrag erlaubt
/// (kein `javascript:`, `data:`, `file:` usw.).
fn is_allowed_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("andromeda://")
}

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("Sitzungsdatei konnte nicht gelesen oder geschrieben werden: {0}")]
    Io(#[from] io::Error),

    #[error("Sitzungsdatei ist beschädigt: {0}")]
    Corrupt(#[from] serde_json::Error),

    #[error("Sitzungsdatei hat die unbekannte Version {0}")]
    UnsupportedVersion(u32),

    #[error("Sitzungsdatei ist unplausibel groß")]
    TooLarge,

    #[error("Verschlüsselung: {0}")]
    Crypto(#[from] secure_store::StoreError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabSnapshot {
    pub title: String,
    pub is_pinned: bool,
    pub is_muted: bool,
    pub history: Vec<String>,
    pub history_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub version: u32,
    pub tabs: Vec<TabSnapshot>,
    pub active_index: usize,
}

impl SessionSnapshot {
    pub fn from_state(state: &BrowserState) -> Self {
        let tabs = state
            .tabs
            .iter()
            .map(|tab| TabSnapshot {
                title: tab.title.clone(),
                is_pinned: tab.is_pinned,
                is_muted: tab.is_muted,
                history: tab.history.clone(),
                history_index: tab.history_index,
            })
            .collect();

        let active_index = state
            .tabs
            .iter()
            .position(|tab| Some(tab.id) == state.active_tab_id)
            .unwrap_or(0);

        Self {
            version: SNAPSHOT_VERSION,
            tabs,
            active_index,
        }
    }

    /// Baut einen Browser-Zustand mit neuen Tab-IDs auf. Ungültige Einträge
    /// werden repariert; ohne Tabs entsteht die Startseite.
    pub fn into_state(self) -> BrowserState {
        let mut state = BrowserState {
            tabs: Vec::new(),
            active_tab_id: None,
            game_mode_enabled: false,
        };

        for snapshot in self.tabs.into_iter().take(MAX_TABS) {
            let mut history: Vec<String> = snapshot
                .history
                .into_iter()
                .filter(|url| is_allowed_url(url))
                .take(MAX_HISTORY_PER_TAB)
                .collect();
            if history.is_empty() {
                history.push(START_PAGE.to_string());
            }
            let index = snapshot.history_index.min(history.len() - 1);

            let mut tab = BrowserTab::new(history[index].clone());
            tab.title = snapshot
                .title
                .chars()
                .take(browser_core::MAX_TITLE_CHARS)
                .collect();
            tab.is_pinned = snapshot.is_pinned;
            tab.is_muted = snapshot.is_muted;
            tab.can_go_back = index > 0;
            tab.can_go_forward = index + 1 < history.len();
            tab.history = history;
            tab.history_index = index;
            tab.navigation_state = NavigationState::Idle;
            state.tabs.push(tab);
        }

        if state.tabs.is_empty() {
            return BrowserState::default();
        }

        let active = self.active_index.min(state.tabs.len() - 1);
        let active_id: Uuid = state.tabs[active].id;
        state.tabs[active].is_active = true;
        state.active_tab_id = Some(active_id);

        state
    }
}

/// Schreibt die Sitzung atomar in `path`.
pub fn save(path: &Path, state: &BrowserState) -> Result<(), SessionError> {
    save_with_key(path, state, None)
}

/// Wie [`save`]; mit Schlüssel wird die Datei verschlüsselt.
pub fn save_with_key(
    path: &Path,
    state: &BrowserState,
    key: Option<&secure_store::Key>,
) -> Result<(), SessionError> {
    let snapshot = SessionSnapshot::from_state(state);
    let json = serde_json::to_string_pretty(&snapshot)?;

    let bytes = match key {
        Some(key) => secure_store::seal(key, json.as_bytes())?,
        None => json.into_bytes(),
    };
    secure_store::write_atomic_private(path, &bytes)?;
    Ok(())
}

/// Lädt eine Sitzung. Fehlt die Datei, startet der Browser mit der Startseite.
pub fn load(path: &Path) -> Result<BrowserState, SessionError> {
    load_with_key(path, None)
}

/// Wie [`load`]; mit Schlüssel werden verschlüsselte Dateien gelesen (alte Klartextdateien auch).
pub fn load_with_key(
    path: &Path,
    key: Option<&secure_store::Key>,
) -> Result<BrowserState, SessionError> {
    match fs::metadata(path) {
        Ok(meta) if meta.len() > MAX_FILE_BYTES => return Err(SessionError::TooLarge),
        _ => {}
    }

    let raw = match fs::read(path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BrowserState::default()),
        Err(error) => return Err(error.into()),
    };

    let plain = match key {
        Some(key) => secure_store::open(key, &raw)?,
        None => raw,
    };
    let snapshot: SessionSnapshot = serde_json::from_slice(&plain)?;

    if snapshot.version != SNAPSHOT_VERSION {
        return Err(SessionError::UnsupportedVersion(snapshot.version));
    }

    Ok(snapshot.into_state())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("andromeda-test-{}-{name}", Uuid::new_v4()))
    }

    #[test]
    fn roundtrip_keeps_tabs_history_and_active_tab() {
        let mut state = BrowserState::default();
        let first = state.active_tab_id.unwrap();
        state.navigate(first, "https://a.test".into()).unwrap();
        state.navigate(first, "https://b.test".into()).unwrap();
        state.go_back(first).unwrap();
        state.set_pinned(first, true).unwrap();
        let second = state.create_tab("https://c.test".into());
        state.activate_tab(second).unwrap();
        state.activate_tab(first).unwrap();

        let path = temp_path("session.json");
        save(&path, &state).unwrap();
        let restored = load(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert_eq!(restored.tabs.len(), 2);
        let active = restored.active_tab().unwrap();
        assert_eq!(active.url, "https://a.test");
        assert!(active.is_pinned);
        assert!(active.can_go_back);
        assert!(active.can_go_forward);
    }

    #[test]
    fn missing_file_yields_start_page() {
        let state = load(&temp_path("missing.json")).unwrap();

        assert_eq!(state.tabs.len(), 1);
        assert_eq!(state.tabs[0].url, START_PAGE);
    }

    #[cfg(unix)]
    #[test]
    fn session_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("andromeda-perm-{}", std::process::id()));
        let path = dir.join("session.json");
        save(&path, &BrowserState::default()).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_file_is_an_error_not_a_crash() {
        let path = temp_path("broken.json");
        fs::write(&path, "{ kein json").unwrap();

        let result = load(&path);
        let _ = fs::remove_file(&path);

        assert!(matches!(result, Err(SessionError::Corrupt(_))));
    }

    #[test]
    fn unknown_version_is_rejected() {
        let path = temp_path("future.json");
        fs::write(&path, r#"{"version":99,"tabs":[],"activeIndex":0}"#).unwrap();

        let result = load(&path);
        let _ = fs::remove_file(&path);

        assert!(matches!(result, Err(SessionError::UnsupportedVersion(99))));
    }

    #[test]
    fn dangerous_urls_in_session_file_are_dropped() {
        let snapshot = SessionSnapshot {
            version: SNAPSHOT_VERSION,
            tabs: vec![TabSnapshot {
                title: "X".into(),
                is_pinned: false,
                is_muted: false,
                history: vec![
                    "javascript:alert(1)".into(),
                    "file:///etc/passwd".into(),
                    "https://ok.test".into(),
                ],
                history_index: 0,
            }],
            active_index: 0,
        };

        let state = snapshot.into_state();

        assert_eq!(state.tabs[0].history, vec!["https://ok.test".to_string()]);
        assert_eq!(state.tabs[0].url, "https://ok.test");
    }

    #[test]
    fn tab_and_history_counts_are_capped() {
        let tab = TabSnapshot {
            title: "X".into(),
            is_pinned: false,
            is_muted: false,
            history: (0..1000).map(|i| format!("https://a.test/{i}")).collect(),
            history_index: 0,
        };
        let snapshot = SessionSnapshot {
            version: SNAPSHOT_VERSION,
            tabs: vec![tab; 600],
            active_index: 0,
        };

        let state = snapshot.into_state();

        assert_eq!(state.tabs.len(), MAX_TABS);
        assert_eq!(state.tabs[0].history.len(), MAX_HISTORY_PER_TAB);
    }

    #[test]
    fn oversized_session_file_is_rejected() {
        let path = temp_path("huge.json");
        fs::write(&path, vec![b' '; (MAX_FILE_BYTES + 1) as usize]).unwrap();

        let result = load(&path);
        let _ = fs::remove_file(&path);

        assert!(matches!(result, Err(SessionError::TooLarge)));
    }

    #[test]
    fn invalid_indices_are_repaired() {
        let snapshot = SessionSnapshot {
            version: SNAPSHOT_VERSION,
            tabs: vec![TabSnapshot {
                title: "X".into(),
                is_pinned: false,
                is_muted: false,
                history: vec!["https://a.test".into()],
                history_index: 42,
            }],
            active_index: 7,
        };

        let state = snapshot.into_state();

        assert_eq!(state.tabs[0].url, "https://a.test");
        assert_eq!(state.active_tab_id, Some(state.tabs[0].id));
    }
}
