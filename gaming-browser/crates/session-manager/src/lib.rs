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

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("Sitzungsdatei konnte nicht gelesen oder geschrieben werden: {0}")]
    Io(#[from] io::Error),

    #[error("Sitzungsdatei ist beschädigt: {0}")]
    Corrupt(#[from] serde_json::Error),

    #[error("Sitzungsdatei hat die unbekannte Version {0}")]
    UnsupportedVersion(u32),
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

        for snapshot in self.tabs {
            let history = if snapshot.history.is_empty() {
                vec![START_PAGE.to_string()]
            } else {
                snapshot.history
            };
            let index = snapshot.history_index.min(history.len() - 1);

            let mut tab = BrowserTab::new(history[index].clone());
            tab.title = snapshot.title;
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
    let snapshot = SessionSnapshot::from_state(state);
    let json = serde_json::to_string_pretty(&snapshot)?;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let tmp_path = path.with_extension("tmp");
    fs::write(&tmp_path, json)?;
    fs::rename(&tmp_path, path)?;

    Ok(())
}

/// Lädt eine Sitzung. Fehlt die Datei, startet der Browser mit der Startseite.
pub fn load(path: &Path) -> Result<BrowserState, SessionError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BrowserState::default()),
        Err(error) => return Err(error.into()),
    };

    let snapshot: SessionSnapshot = serde_json::from_str(&text)?;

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
