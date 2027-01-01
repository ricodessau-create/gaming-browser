#![forbid(unsafe_code)]
//! Vertrag zwischen Oberfläche (TypeScript) und Browser-Host (Rust).
//!
//! Alle Nachrichten sind JSON. Befehle: `{"type":"navigate","payload":{...}}`.
//! Tab-IDs werden als Strings übertragen. Die Typen in
//! `apps/desktop/src/bridge/contract.ts` spiegeln diese Datei.

use network_engine::{PrivacyPolicy, PrivacySettings, SitePrivacyOverrides};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShieldsLevelDto {
    Off,
    Standard,
    Strict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchEngineDto {
    DuckDuckGo,
    Brave,
    Google,
    Bing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "payload",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    GetState,
    CreateTab {
        url: Option<String>,
    },
    CloseTab {
        tab_id: String,
    },
    ActivateTab {
        tab_id: String,
    },
    Navigate {
        tab_id: String,
        input: String,
    },
    GoBack {
        tab_id: String,
    },
    GoForward {
        tab_id: String,
    },
    /// Die Webview meldet, dass eine Seite fertig geladen hat (oder gescheitert ist).
    FinishLoading {
        tab_id: String,
        title: String,
        success: bool,
    },
    /// Zeigt die fertige Datei im Dateimanager (öffnet sie nie). Der Pfad kommt nur vom Host.
    RevealDownload {
        id: String,
    },
    RemoveDownload {
        id: String,
    },
    /// Entfernt abgeschlossene/fehlgeschlagene Einträge aus der Liste (Dateien bleiben).
    ClearDownloads,
    /// Seite neu laden (die native Webview führt das aus; der Host prüft nur die ID).
    Reload {
        tab_id: String,
    },
    /// Lesezeichen für die Seite des Tabs setzen bzw. entfernen.
    ToggleBookmark {
        tab_id: String,
    },
    /// Ordner eines Lesezeichens setzen (`None`/leer = ohne Ordner).
    SetBookmarkFolder {
        id: String,
        folder: Option<String>,
    },
    /// Importiert Lesezeichen aus dem Text einer Netscape-HTML-Datei (max. 5 MB).
    ImportBookmarks {
        html: String,
    },
    /// Schreibt alle Lesezeichen als HTML-Datei in den Download-Ordner.
    ExportBookmarks,
    /// Schreibt die Lesezeichen verschlüsselt (Passphrase) als Sync-Datei in den Download-Ordner.
    ExportSync {
        passphrase: String,
    },
    /// Liest eine Sync-Datei (Text) und fügt neue Lesezeichen hinzu; vorhandene bleiben.
    ImportSync {
        data: String,
        passphrase: String,
    },
    RemoveBookmark {
        id: String,
    },
    RemoveHistoryEntry {
        id: String,
    },
    ClearHistory,
    /// Verlaufseinträge löschen, die älter als `days` Tage sind.
    PruneHistory {
        days: u32,
    },
    /// Nur den Zwischenspeicher leeren; Anmeldungen bleiben (führt die Desktop-App aus).
    ClearCache,
    /// Verlauf und Lesezeichen abrufen (Antwort: `library`).
    GetLibrary,
    /// Adressleisten-Vorschläge aus Lesezeichen und Verlauf (Antwort: `suggestions`).
    Suggest {
        query: String,
    },
    /// Löscht Tabs, Verlauf und die gespeicherte Sitzung; die Engine-Daten (Cookies, Cache)
    /// löscht die native Hülle.
    ClearBrowsingData,
    SetPinned {
        tab_id: String,
        pinned: bool,
    },
    SetMuted {
        tab_id: String,
        muted: bool,
    },
    /// Speicherlimit des Browsers in MB (`None` = aus).
    GetPasswords,
    /// Neuer Eintrag; gleiche Seite und Benutzername ersetzen das Passwort.
    SavePassword {
        site: String,
        username: String,
        password: String,
    },
    RemovePassword {
        id: String,
    },
    /// Klartext für „Anzeigen“; nur die Oberfläche darf das aufrufen.
    RevealPassword {
        id: String,
    },
    GeneratePassword,
    /// In die aktive Seite eintragen (führt nur die Desktop-App aus).
    FillPassword {
        id: String,
    },
    /// Laufenden Download abbrechen.
    CancelDownload {
        id: String,
    },
    /// Auf der aktiven Seite suchen (führt nur die Desktop-App aus).
    FindInPage {
        text: String,
        backwards: bool,
    },
    SetSidePanel {
        panel: Option<SidePanelDto>,
    },
    SetRamLimit {
        mb: Option<u64>,
    },
    /// CPU-Anteil, den jede Seite höchstens nutzen soll.
    SetCpuLimit {
        percent: Option<u8>,
    },
    /// Bandbreite je Seite in Mbit/s.
    SetNetworkLimit {
        mbit: Option<u32>,
    },
    SetGameMode {
        enabled: bool,
    },
    SetShieldsLevel {
        level: ShieldsLevelDto,
    },
    SetSiteShields {
        host: String,
        enabled: bool,
    },
    SetSearchEngine {
        engine: SearchEngineDto,
    },
    /// Privatmodus: Es wird nichts auf die Festplatte geschrieben (keine Sitzung, kein Verlauf).
    SetPrivateMode {
        enabled: bool,
    },
    GetPrivacyPolicy,
    SetGlobalPrivacySettings {
        settings: PrivacySettings,
    },
    SetSitePrivacyOverrides {
        url: String,
        overrides: Option<SitePrivacyOverrides>,
    },
    /// Eine Netzwerkanfrage einer Seite bewerten (Werbe-/Tracker-Blocker).
    EvaluateRequest {
        url: String,
        source_url: String,
        resource: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadStatusDto {
    InProgress,
    Done,
    Failed,
    Cancelled,
    /// Als zweiter automatischer Download kurz nach einem anderen abgewiesen.
    Blocked,
}

/// Eintrag ohne Passwort.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordDto {
    pub id: String,
    pub origin: String,
    pub username: String,
    /// Passt zur Seite im aktiven Tab.
    pub matches: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadDto {
    pub id: String,
    pub file_name: String,
    pub url: String,
    pub status: DownloadStatusDto,
    /// Dateityp kann beim Öffnen Code ausführen (z. B. .exe, .sh, .jar).
    pub dangerous: bool,
    pub received_bytes: u64,
    /// Gesamtgröße, falls der Server sie nennt.
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItemDto {
    pub id: String,
    pub title: String,
    pub url: String,
    pub visited_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionDto {
    pub title: String,
    pub url: String,
    pub bookmarked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookmarkDto {
    pub id: String,
    pub title: String,
    pub url: String,
    pub folder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabDto {
    /// JavaScript-Speicher der Seite in MB (nur Windows).
    pub heap_mb: Option<u32>,
    /// Rechenzeit der Seite in Prozent eines Kerns seit der letzten Messung (nur Windows).
    pub cpu_percent: Option<u8>,
    pub id: String,
    pub title: String,
    pub url: String,
    pub is_active: bool,
    pub is_pinned: bool,
    pub is_muted: bool,
    pub is_sleeping: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
}

/// Feste Seiten, die neben dem Tab in einer Leiste laufen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SidePanelDto {
    Twitch,
    Discord,
    Whatsapp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateDto {
    /// Geöffnete Seitenleiste; wird nicht gespeichert.
    pub side_panel: Option<SidePanelDto>,
    pub tabs: Vec<TabDto>,
    pub active_tab_id: Option<String>,
    pub game_mode_enabled: bool,
    pub game_ram_limit_mb: Option<u64>,
    pub game_cpu_limit_percent: Option<u8>,
    pub shields_level: ShieldsLevelDto,
    pub search_engine: SearchEngineDto,
    pub blocked_count: u64,
    /// Auf der aktiven Seite blockierte Anfragen; `None`, wo nicht zählbar.
    pub page_blocked: Option<u32>,
    /// Domains in der großen Sperrliste.
    pub blocklist_entries: u64,
    pub private_mode: bool,
    /// Ob die Seite des aktiven Tabs ein Lesezeichen ist.
    pub active_bookmarked: bool,
    /// Zähler, der bei jeder Änderung an Verlauf/Lesezeichen steigt (UI lädt dann neu).
    pub library_revision: u64,
    /// Downloads dieser Sitzung (nur im Speicher, nie auf der Platte).
    pub downloads: Vec<DownloadDto>,
    /// Host der aktiven Seite (nur bei Webseiten).
    pub active_host: Option<String>,
    /// Ob Shields auf der aktiven Seite an sind (nur bei Webseiten).
    pub active_site_shields_enabled: Option<bool>,
    /// Datenschutz-Schalter (camelCase-Namen), die auf dieser Plattform noch nichts bewirken.
    pub unavailable_privacy: Vec<String>,
    /// Eingestelltes Speicherlimit in MB.
    pub ram_limit_mb: Option<u64>,
    /// Gemessener Speicherverbrauch des Browsers in MB (nur Desktop, sonst `None`).
    pub memory_mb: Option<u64>,
    pub cpu_limit_percent: Option<u8>,
    pub network_limit_mbit: Option<u32>,
    /// `false`, wo CPU- und Netzwerk-Limiter noch nichts bewirken.
    pub limiters_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "payload",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Response {
    State(StateDto),
    PrivacyPolicy(PrivacyPolicy),
    Suggestions {
        items: Vec<SuggestionDto>,
    },
    Library {
        history: Vec<HistoryItemDto>,
        bookmarks: Vec<BookmarkDto>,
    },
    Passwords {
        items: Vec<PasswordDto>,
        /// `false`: kein Schlüssel oder die Datei ist nicht lesbar.
        available: bool,
    },
    Password {
        password: String,
    },
    Imported {
        added: u32,
        skipped: u32,
    },
    Verdict {
        allowed: bool,
        reason: Option<String>,
    },
    Error {
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_dto_serializes_sleeping_state_as_camel_case() {
        let tab = TabDto {
            heap_mb: None,
            cpu_percent: None,
            id: "tab-1".into(),
            title: "Example".into(),
            url: "https://example.com".into(),
            is_active: false,
            is_pinned: false,
            is_muted: false,
            is_sleeping: true,
            can_go_back: false,
            can_go_forward: false,
            is_loading: false,
        };
        let value = serde_json::to_value(tab).unwrap();
        assert!(value["isSleeping"].as_bool().unwrap());
    }

    #[test]
    fn commands_use_tagged_camel_case_json() {
        let command = Command::Navigate {
            tab_id: "abc".into(),
            input: "rust".into(),
        };

        let json = serde_json::to_string(&command).unwrap();

        assert_eq!(
            json,
            r#"{"type":"navigate","payload":{"tabId":"abc","input":"rust"}}"#
        );
        assert_eq!(serde_json::from_str::<Command>(&json).unwrap(), command);
    }

    #[test]
    fn unit_command_has_no_payload() {
        let json = serde_json::to_string(&Command::GetState).unwrap();

        assert_eq!(json, r#"{"type":"getState"}"#);
    }

    #[test]
    fn unknown_commands_are_rejected() {
        assert!(serde_json::from_str::<Command>(r#"{"type":"formatDisk"}"#).is_err());
    }

    #[test]
    fn errors_serialize_with_message() {
        let json = serde_json::to_string(&Response::Error {
            message: "x".into(),
        })
        .unwrap();

        assert_eq!(json, r#"{"type":"error","payload":{"message":"x"}}"#);
    }
}
