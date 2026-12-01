
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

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
        }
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
        Self {
            tabs: vec![BrowserTab::new("andromeda://start".to_string())],
            active_tab_id: None,
            game_mode_enabled: false,
        }
    }
}

#[derive(Debug, Error)]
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

    pub fn navigate(
        &mut self,
        tab_id: Uuid,
        url: String,
    ) -> Result<(), BrowserCoreError> {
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
        let active_id = self
            .active_tab_id
            .ok_or(BrowserCoreError::NoActiveTab)?;

        self.tabs
            .iter()
            .find(|tab| tab.id == active_id)
            .ok_or(BrowserCoreError::TabNotFound)
    }
}
