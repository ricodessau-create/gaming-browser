#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const START_PAGE: &str = "andromeda://start";
pub const MAX_TITLE_CHARS: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum NavigationState {
    Idle,
    Loading,
    Loaded,
    Failed,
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
    pub history: Vec<String>,
    pub history_index: usize,
}

impl BrowserTab {
    pub fn new(url: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: "Neuer Tab".to_string(),
            history: vec![url.clone()],
            history_index: 0,
            url,
            is_active: false,
            is_pinned: false,
            is_muted: false,
            can_go_back: false,
            can_go_forward: false,
            navigation_state: NavigationState::Idle,
        }
    }

    fn sync_history_flags(&mut self) {
        self.can_go_back = self.history_index > 0;
        self.can_go_forward = self.history_index + 1 < self.history.len();
        self.url = self.history[self.history_index].clone();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserState {
    pub tabs: Vec<BrowserTab>,
    pub active_tab_id: Option<Uuid>,
    pub game_mode_enabled: bool,
}

impl Default for BrowserState {
    fn default() -> Self {
        let mut tab = BrowserTab::new(START_PAGE.to_string());
        tab.is_active = true;
        let id = tab.id;

        Self {
            tabs: vec![tab],
            active_tab_id: Some(id),
            game_mode_enabled: false,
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

    #[error("Es gibt keinen Verlaufseintrag in diese Richtung")]
    NoHistoryEntry,
}

impl BrowserState {
    fn tab_mut(&mut self, tab_id: Uuid) -> Result<&mut BrowserTab, BrowserCoreError> {
        self.tabs
            .iter_mut()
            .find(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)
    }

    pub fn tab(&self, tab_id: Uuid) -> Result<&BrowserTab, BrowserCoreError> {
        self.tabs
            .iter()
            .find(|tab| tab.id == tab_id)
            .ok_or(BrowserCoreError::TabNotFound)
    }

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
            let mut tab = BrowserTab::new(START_PAGE.to_string());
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

    /// Navigiert einen Tab zu einer neuen URL. Vorwärts-Verlauf wird verworfen.
    pub fn navigate(&mut self, tab_id: Uuid, url: String) -> Result<(), BrowserCoreError> {
        let tab = self.tab_mut(tab_id)?;

        tab.history.truncate(tab.history_index + 1);
        tab.history.push(url);
        tab.history_index = tab.history.len() - 1;
        tab.sync_history_flags();
        tab.navigation_state = NavigationState::Loading;

        Ok(())
    }

    pub fn go_back(&mut self, tab_id: Uuid) -> Result<(), BrowserCoreError> {
        let tab = self.tab_mut(tab_id)?;

        if tab.history_index == 0 {
            return Err(BrowserCoreError::NoHistoryEntry);
        }

        tab.history_index -= 1;
        tab.sync_history_flags();
        tab.navigation_state = NavigationState::Loading;

        Ok(())
    }

    pub fn go_forward(&mut self, tab_id: Uuid) -> Result<(), BrowserCoreError> {
        let tab = self.tab_mut(tab_id)?;

        if tab.history_index + 1 >= tab.history.len() {
            return Err(BrowserCoreError::NoHistoryEntry);
        }

        tab.history_index += 1;
        tab.sync_history_flags();
        tab.navigation_state = NavigationState::Loading;

        Ok(())
    }

    pub fn finish_loading(
        &mut self,
        tab_id: Uuid,
        title: String,
        success: bool,
    ) -> Result<(), BrowserCoreError> {
        let tab = self.tab_mut(tab_id)?;

        // Titel kommen von Webseiten und sind nicht vertrauenswürdig.
        // Ein leerer Titel lässt den bisherigen unverändert.
        if !title.trim().is_empty() {
            tab.title = title.chars().take(MAX_TITLE_CHARS).collect();
        }
        tab.navigation_state = if success {
            NavigationState::Loaded
        } else {
            NavigationState::Failed
        };

        Ok(())
    }

    pub fn set_pinned(&mut self, tab_id: Uuid, pinned: bool) -> Result<(), BrowserCoreError> {
        self.tab_mut(tab_id)?.is_pinned = pinned;
        Ok(())
    }

    pub fn set_muted(&mut self, tab_id: Uuid, muted: bool) -> Result<(), BrowserCoreError> {
        self.tab_mut(tab_id)?.is_muted = muted;
        Ok(())
    }

    pub fn set_game_mode(&mut self, enabled: bool) {
        self.game_mode_enabled = enabled;
    }

    pub fn active_tab(&self) -> Result<&BrowserTab, BrowserCoreError> {
        let active_id = self.active_tab_id.ok_or(BrowserCoreError::NoActiveTab)?;

        self.tab(active_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_has_active_start_tab() {
        let state = BrowserState::default();

        assert_eq!(state.tabs.len(), 1);
        let active = state.active_tab().expect("aktiver Tab erwartet");
        assert!(active.is_active);
        assert_eq!(active.url, START_PAGE);
    }

    #[test]
    fn create_tab_activates_only_the_new_tab() {
        let mut state = BrowserState::default();
        let id = state.create_tab("https://example.com".into());

        assert_eq!(state.active_tab_id, Some(id));
        assert_eq!(state.tabs.iter().filter(|tab| tab.is_active).count(), 1);
    }

    #[test]
    fn closing_last_tab_creates_fresh_start_tab() {
        let mut state = BrowserState::default();
        let id = state.active_tab_id.unwrap();

        state.close_tab(id).unwrap();

        assert_eq!(state.tabs.len(), 1);
        assert_ne!(state.tabs[0].id, id);
        assert_eq!(state.active_tab_id, Some(state.tabs[0].id));
    }

    #[test]
    fn closing_inactive_tab_keeps_active_tab() {
        let mut state = BrowserState::default();
        let first = state.active_tab_id.unwrap();
        let second = state.create_tab("https://example.com".into());

        state.close_tab(first).unwrap();

        assert_eq!(state.active_tab_id, Some(second));
    }

    #[test]
    fn history_back_forward_and_truncate() {
        let mut state = BrowserState::default();
        let id = state.active_tab_id.unwrap();

        state.navigate(id, "https://a.test".into()).unwrap();
        state.navigate(id, "https://b.test".into()).unwrap();
        assert!(state.tab(id).unwrap().can_go_back);
        assert!(!state.tab(id).unwrap().can_go_forward);

        state.go_back(id).unwrap();
        assert_eq!(state.tab(id).unwrap().url, "https://a.test");
        assert!(state.tab(id).unwrap().can_go_forward);

        state.navigate(id, "https://c.test".into()).unwrap();
        assert!(!state.tab(id).unwrap().can_go_forward);
        assert_eq!(state.go_forward(id), Err(BrowserCoreError::NoHistoryEntry));
    }

    #[test]
    fn go_back_at_start_fails() {
        let mut state = BrowserState::default();
        let id = state.active_tab_id.unwrap();

        assert_eq!(state.go_back(id), Err(BrowserCoreError::NoHistoryEntry));
    }

    #[test]
    fn unknown_tab_is_reported() {
        let mut state = BrowserState::default();

        assert_eq!(
            state.navigate(Uuid::new_v4(), "https://x.test".into()),
            Err(BrowserCoreError::TabNotFound)
        );
    }

    #[test]
    fn overlong_titles_are_truncated() {
        let mut state = BrowserState::default();
        let id = state.active_tab_id.unwrap();

        state.finish_loading(id, "x".repeat(10_000), true).unwrap();

        assert_eq!(
            state.tab(id).unwrap().title.chars().count(),
            MAX_TITLE_CHARS
        );
    }

    #[test]
    fn empty_title_keeps_previous_title() {
        let mut state = BrowserState::default();
        let id = state.active_tab_id.unwrap();
        state.finish_loading(id, "Seite".into(), true).unwrap();

        state.finish_loading(id, "  ".into(), true).unwrap();

        assert_eq!(state.tab(id).unwrap().title, "Seite");
    }

    #[test]
    fn finish_loading_updates_title_and_state() {
        let mut state = BrowserState::default();
        let id = state.active_tab_id.unwrap();

        state.finish_loading(id, "Beispiel".into(), true).unwrap();

        let tab = state.tab(id).unwrap();
        assert_eq!(tab.title, "Beispiel");
        assert_eq!(tab.navigation_state, NavigationState::Loaded);
    }
}
