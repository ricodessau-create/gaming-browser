#![forbid(unsafe_code)]
//! Browser-Host: verbindet alle Crates und beantwortet IPC-Befehle der Oberfläche.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use browser_core::{BrowserState, NavigationState};
use game_engine::{GameModeController, GameModeProfile};
use ipc_contract::{
    BookmarkDto, Command, DownloadDto, DownloadStatusDto, HistoryItemDto, PasswordDto, Response,
    SearchEngineDto, ShieldsLevelDto, SidePanelDto, StateDto, SuggestionDto, TabDto,
};
use library::Library;
use licensing::{Edition, Feature};
use network_engine::{
    BlockReason, ContentBlocker, NavTarget, PrivacyPolicy, PrivacySettings, ResourceType,
    SearchEngine, ShieldsLevel, SitePrivacyOverrides, Verdict, resolve_input,
    strip_tracking_params, upgrade_to_https,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use session_manager::SessionSnapshot;
use url::Url;
use uuid::Uuid;

pub struct Host {
    state: BrowserState,
    /// `Arc`, damit der Netzfilter seinen eigenen Stand halten kann ([`RequestFilter`]).
    blocker: Arc<ContentBlocker>,
    game_mode: GameModeController,
    search_engine: SearchEngine,
    edition: Edition,
    session_path: Option<PathBuf>,
    /// Zuletzt geschriebener Stand, damit nicht jeder Befehl die Platte beschäftigt.
    saved_session: Option<SessionSnapshot>,
    /// Nur im Speicher; wird nie gesichert.
    private_mode: bool,
    /// Stand vor dem Privatmodus; wird beim Verlassen wiederhergestellt.
    before_private: Option<BeforePrivate>,
    library: Library,
    library_path: Option<PathBuf>,
    privacy_path: Option<PathBuf>,
    /// Speicherlimit in MB; steht als reine Zahl in `ramlimit` neben der Sitzung.
    ram_limit_mb: Option<u64>,
    ram_limit_path: Option<PathBuf>,
    side_panel: Option<SidePanelDto>,
    cpu_limit_percent: Option<u8>,
    network_limit_mbit: Option<u32>,
    privacy_policy: Arc<PrivacyPolicy>,
    settings_path: Option<PathBuf>,
    library_revision: u64,
    downloads: Vec<DownloadDto>,
    /// Schlüssel für Sitzung und Bibliothek auf der Platte (`None` = Klartext, nur Tests).
    key: Option<secure_store::Key>,
    /// `None` ohne Schlüssel oder ohne Speicherort: Passwörter nie im Klartext.
    vault: Option<passwords::Vault>,
    blocklist_path: Option<PathBuf>,
}

struct BeforePrivate {
    state: BrowserState,
    policy: Arc<PrivacyPolicy>,
    blocker: Arc<ContentBlocker>,
}

/// Auswahl bei Shields und Suche (verschlüsselt in `settings.json`; die Websites ohne
/// Shields verraten besuchte Seiten).
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedSettings {
    shields_level: ShieldsLevelDto,
    sites_without_shields: Vec<String>,
    search_engine: SearchEngineDto,
}

/// Stand der Regeln für den Netzfilter. Er entscheidet damit, ohne auf den Host zu warten:
/// Eine Anfrage darf nie ungeprüft durchgehen, nur weil gerade ein Befehl läuft.
#[derive(Clone)]
pub struct RequestFilter {
    blocker: Arc<ContentBlocker>,
    policy: Arc<PrivacyPolicy>,
}

impl RequestFilter {
    /// Ob eine Unterressource der Seite `page` gesperrt wird.
    pub fn blocks(
        &self,
        page: Option<&Url>,
        request: &Url,
        is_image: bool,
        is_script: bool,
    ) -> bool {
        let settings = page.map_or_else(
            || self.policy.global.clone(),
            |page| self.policy.settings_for(page),
        );
        self.blocker
            .blocks_subresource(page, request, is_image, is_script, &settings)
    }
}

impl Host {
    /// Neuer Host. Mit `session_path` wird die Sitzung geladen und nach
    /// jeder Änderung gespeichert.
    pub fn new(session_path: Option<PathBuf>, edition: Edition) -> Self {
        Self::with_key(session_path, edition, None)
    }

    /// Wie [`Host::new`]; mit Schlüssel werden `session.json` und `library.json` verschlüsselt.
    /// Alte Klartextdateien werden gelesen und beim nächsten Speichern verschlüsselt.
    pub fn with_key(
        session_path: Option<PathBuf>,
        edition: Edition,
        key: Option<secure_store::Key>,
    ) -> Self {
        let state = match &session_path {
            Some(path) if edition.allows(Feature::SessionRestore) => {
                session_manager::load_with_key(path, key.as_ref()).unwrap_or_default()
            }
            _ => BrowserState::default(),
        };

        let library_path = session_path
            .as_ref()
            .map(|path| path.with_file_name("library.json"));
        let library = library_path
            .as_deref()
            .and_then(|path| Library::load_with_key(path, key.as_ref()).ok())
            .unwrap_or_default();
        let privacy_path = session_path
            .as_ref()
            .map(|path| path.with_file_name("privacy.json"));
        let ram_limit_path = privacy_path
            .as_ref()
            .map(|path| path.with_file_name("ramlimit"));
        let cpu_limit_percent = read_limit(ram_limit_path.as_deref(), "cpulimit");
        let network_limit_mbit = read_limit(ram_limit_path.as_deref(), "netlimit");
        // Zuletzt heruntergeladene Sperrliste; fehlt sie, gilt die eingebaute.
        let blocklist_path = session_path
            .as_ref()
            .map(|path| path.with_file_name("blocklist.txt"));
        if let Some(text) = blocklist_path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
        {
            let _ = network_engine::install_blocklist(&text);
        }
        let vault = session_path
            .as_ref()
            .zip(key.as_ref())
            .map(|(path, key)| passwords::Vault::open(path.with_file_name("passwords.bin"), key));
        let privacy_policy: PrivacyPolicy = privacy_path
            .as_deref()
            .and_then(|path| load_sealed(path, key.as_ref()).ok())
            .unwrap_or_default();
        let settings_path = session_path
            .as_ref()
            .map(|path| path.with_file_name("settings.json"));
        let mut blocker = ContentBlocker::default();
        let mut search_engine = SearchEngine::default();
        if let Some(saved) = settings_path
            .as_deref()
            .and_then(|path| load_sealed::<SavedSettings>(path, key.as_ref()).ok())
        {
            blocker.set_level(shields_from_dto(saved.shields_level));
            for site in &saved.sites_without_shields {
                blocker.set_site_enabled(site, false);
            }
            search_engine = search_engine_from_dto(saved.search_engine);
        }

        Self {
            state,
            blocker: Arc::new(blocker),
            game_mode: GameModeController::new(GameModeProfile::default()),
            search_engine,
            edition,
            session_path,
            saved_session: None,
            private_mode: false,
            before_private: None,
            library,
            library_path,
            privacy_path,
            ram_limit_mb: ram_limit_path
                .as_ref()
                .and_then(|path| std::fs::read_to_string(path).ok())
                .and_then(|text| text.trim().parse().ok()),
            ram_limit_path,
            side_panel: None,
            cpu_limit_percent,
            network_limit_mbit,
            blocklist_path,
            vault,
            privacy_policy: Arc::new(privacy_policy),
            settings_path,
            library_revision: 0,
            downloads: Vec::new(),
            key,
        }
    }

    /// Globale und websitebezogene Datenschutzrichtlinien (werden verschlüsselt gespeichert).
    pub fn privacy_policy(&self) -> &PrivacyPolicy {
        &self.privacy_policy
    }

    pub fn set_global_privacy_settings(&mut self, settings: PrivacySettings) {
        Arc::make_mut(&mut self.privacy_policy).global = settings;
        self.persist_privacy_policy();
    }

    pub fn set_site_privacy_overrides(
        &mut self,
        url: &Url,
        overrides: Option<SitePrivacyOverrides>,
    ) -> Result<String, String> {
        let origin = Arc::make_mut(&mut self.privacy_policy)
            .set_site_overrides(url, overrides)
            .map_err(str::to_string)?;
        self.persist_privacy_policy();
        Ok(origin)
    }

    /// Beginnt einen Download: prüft die Quelle und bereinigt den Dateinamen. `None` = ablehnen.
    /// Gibt `(Kennung, sicherer Dateiname)` zurück. Nicht über IPC erreichbar, damit die
    /// Oberfläche keine Downloads vortäuschen kann.
    pub fn begin_download(&mut self, url: &Url, suggested_name: &str) -> Option<(String, String)> {
        if !downloads::is_allowed_source(url) {
            return None;
        }
        let file_name = downloads::sanitize_file_name(suggested_name);
        let id = Uuid::new_v4().to_string();
        self.downloads.insert(
            0,
            DownloadDto {
                id: id.clone(),
                dangerous: downloads::is_dangerous(&file_name),
                received_bytes: 0,
                total_bytes: None,
                file_name: file_name.clone(),
                url: url.to_string(),
                status: DownloadStatusDto::InProgress,
            },
        );
        self.downloads.truncate(100);
        Some((id, file_name))
    }

    /// Meldet das Ende eines Downloads (`file_name` ist der endgültige Name, falls bekannt).
    /// Ob die Sperrliste neu geladen werden sollte: nur bei eingeschaltetem Werbeblocker und
    /// wenn die letzte Fassung fehlt oder älter als `max_age` ist.
    pub fn blocklist_outdated(&self, max_age: std::time::Duration) -> bool {
        let Some(path) = &self.blocklist_path else {
            return false;
        };
        self.privacy_policy.global.ad_blocking_enabled
            && std::fs::metadata(path)
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.elapsed().ok())
                .is_none_or(|age| age > max_age)
    }

    /// Übernimmt eine heruntergeladene Sperrliste und speichert sie. `false` = unbrauchbar.
    pub fn update_blocklist(&mut self, text: &str) -> bool {
        let Some(list) = network_engine::install_blocklist(text) else {
            return false;
        };
        if let Some(path) = &self.blocklist_path {
            let temporary = path.with_extension("tmp");
            if let Err(error) =
                std::fs::write(&temporary, list).and_then(|()| std::fs::rename(&temporary, path))
            {
                eprintln!("Sperrliste konnte nicht gespeichert werden: {error}");
            }
        }
        true
    }

    fn change_vault(
        &mut self,
        change: impl FnOnce(
            &mut passwords::Vault,
            &secure_store::Key,
        ) -> Result<(), passwords::VaultError>,
    ) -> Result<(), String> {
        if self.private_mode {
            return Err("Im Privatmodus wird nichts gespeichert".into());
        }
        match (&mut self.vault, &self.key) {
            (Some(vault), Some(key)) => change(vault, key).map_err(|error| error.to_string()),
            _ => Err("Passwörter sind nicht verfügbar (kein Schlüssel)".into()),
        }
    }

    fn password_list(&self) -> Response {
        let active = self.active_origin();
        let Some(vault) = self.vault.as_ref().filter(|vault| !vault.unreadable()) else {
            return Response::Passwords {
                items: Vec::new(),
                available: false,
            };
        };
        let mut items: Vec<PasswordDto> = vault
            .entries()
            .iter()
            .map(|entry| PasswordDto {
                id: entry.id.clone(),
                origin: entry.origin.clone(),
                username: entry.username.clone(),
                matches: active.as_deref() == Some(entry.origin.as_str()),
            })
            .collect();
        items.sort_by(|a, b| {
            (!a.matches, &a.origin, &a.username).cmp(&(!b.matches, &b.origin, &b.username))
        });
        Response::Passwords {
            items,
            available: true,
        }
    }

    fn active_origin(&self) -> Option<String> {
        let tab = self.state.tab(self.state.active_tab_id?).ok()?;
        passwords::normalize_origin(&tab.url)
    }

    /// Zugangsdaten eines Eintrags – nur, wenn `page` genau dessen Herkunft hat.
    pub fn credentials_for(&self, id: &str, page: &Url) -> Option<(String, String, String)> {
        let entry = self.vault.as_ref()?.get(id)?;
        (page.origin().ascii_serialization() == entry.origin).then(|| {
            (
                entry.origin.clone(),
                entry.username.clone(),
                entry.password.clone(),
            )
        })
    }

    /// Vermerkt den zuletzt angelegten Download als abgewiesen.
    pub fn block_download(&mut self, id: &str) {
        if let Some(entry) = self.downloads.iter_mut().find(|entry| entry.id == id) {
            entry.status = DownloadStatusDto::Blocked;
        }
    }

    /// Fortschritt eines laufenden Downloads.
    pub fn download_progress(&mut self, id: &str, received: u64, total: Option<u64>) {
        if let Some(entry) = self
            .downloads
            .iter_mut()
            .find(|entry| entry.id == id && entry.status == DownloadStatusDto::InProgress)
        {
            entry.received_bytes = received;
            entry.total_bytes = total;
        }
    }

    pub fn download_cancelled(&self, id: &str) -> bool {
        self.downloads
            .iter()
            .any(|entry| entry.id == id && entry.status == DownloadStatusDto::Cancelled)
    }

    pub fn finish_download(&mut self, id: &str, success: bool, file_name: Option<String>) {
        if let Some(entry) = self.downloads.iter_mut().find(|entry| {
            entry.id == id
                && !matches!(
                    entry.status,
                    DownloadStatusDto::Cancelled | DownloadStatusDto::Blocked
                )
        }) {
            entry.status = if success {
                DownloadStatusDto::Done
            } else {
                DownloadStatusDto::Failed
            };
            if let Some(name) = file_name {
                entry.dangerous = downloads::is_dangerous(&name);
                entry.file_name = name;
            }
        }
    }

    /// Content-Blocker-Regeln (WebKit-Format) für Unterressourcen der Seite `url`.
    pub fn webkit_rules(&self, url: &Url) -> Option<network_engine::PageRules> {
        self.blocker
            .page_rules(url.host_str(), &self.privacy_policy.settings_for(url))
    }

    /// Aktueller Stand der Regeln; nach jedem Befehl neu holen.
    pub fn request_filter(&self) -> RequestFilter {
        RequestFilter {
            blocker: self.blocker.clone(),
            policy: self.privacy_policy.clone(),
        }
    }

    /// „Strikt“ und Shields für diese Seite aktiv: nie ungefiltert laden.
    pub fn shields_fail_closed_for(&self, url: &Url) -> bool {
        self.shields_fail_closed() && self.blocker.shields_active(url.host_str())
    }

    /// Effektive Datenschutz-Schalter und ausdrückliche Ausnahmen für die Website von `url`.
    pub fn page_privacy(&self, url: &Url) -> (PrivacySettings, SitePrivacyOverrides) {
        (
            self.privacy_policy.settings_for(url),
            self.privacy_policy.overrides_for(url),
        )
    }

    /// Alle Lesezeichen als Netscape-HTML.
    pub fn bookmarks_html(&self) -> String {
        self.library.export_html()
    }

    /// Dateiname eines fertig geladenen Downloads (für „Im Ordner zeigen“).
    pub fn finished_download_name(&self, id: &str) -> Option<String> {
        self.downloads
            .iter()
            .find(|entry| entry.id == id && entry.status == DownloadStatusDto::Done)
            .map(|entry| entry.file_name.clone())
    }

    /// Im Modus „Strikt“ darf eine Seite nicht ungefiltert laden, wenn der Filter fehlschlägt.
    pub fn shields_fail_closed(&self) -> bool {
        self.blocker.level() == network_engine::ShieldsLevel::Strict
    }

    pub fn handle(&mut self, command: Command) -> Response {
        match self.apply(command) {
            Ok(response) => response,
            Err(message) => Response::Error { message },
        }
    }

    fn apply(&mut self, command: Command) -> Result<Response, String> {
        match command {
            Command::GetState => return Ok(self.snapshot()),

            Command::GetPrivacyPolicy => {
                return Ok(Response::PrivacyPolicy(PrivacyPolicy::clone(
                    &self.privacy_policy,
                )));
            }

            Command::SetGlobalPrivacySettings { settings } => {
                self.set_global_privacy_settings(settings);
                return Ok(Response::PrivacyPolicy(PrivacyPolicy::clone(
                    &self.privacy_policy,
                )));
            }

            Command::SetSitePrivacyOverrides { url, overrides } => {
                let url = Url::parse(&url)
                    .map_err(|error| format!("Ungültige Website-Adresse: {error}"))?;
                self.set_site_privacy_overrides(&url, overrides)?;
                return Ok(Response::PrivacyPolicy(PrivacyPolicy::clone(
                    &self.privacy_policy,
                )));
            }

            Command::EvaluateRequest {
                url,
                source_url,
                resource,
            } => {
                return self.evaluate_request(&url, &source_url, &resource);
            }

            Command::CreateTab { url } => {
                let target = match url {
                    Some(input) => self.resolve(&input),
                    None => NavTarget::Internal(browser_core::START_PAGE.to_string()),
                };
                let id = self.state.create_tab(target.as_string());
                self.observe(&target);
                self.state.activate_tab(id).map_err(|e| e.to_string())?;
            }

            Command::CloseTab { tab_id } => {
                self.state
                    .close_tab(parse_id(&tab_id)?)
                    .map_err(|e| e.to_string())?;
            }

            Command::ActivateTab { tab_id } => {
                let id = parse_id(&tab_id)?;
                self.state.activate_tab(id).map_err(|e| e.to_string())?;
                let url = self.state.tab(id).map_err(|e| e.to_string())?.url.clone();
                if let Ok(parsed) = Url::parse(&url) {
                    self.game_mode.observe_navigation(&parsed);
                }
            }

            Command::Navigate { tab_id, input } => {
                let id = parse_id(&tab_id)?;
                let target = self.resolve(&input);
                self.state
                    .navigate(id, target.as_string())
                    .map_err(|e| e.to_string())?;
                if self.state.active_tab_id == Some(id) {
                    self.observe(&target);
                }
            }

            Command::GoBack { tab_id } => {
                self.state
                    .go_back(parse_id(&tab_id)?)
                    .map_err(|e| e.to_string())?;
            }

            Command::GoForward { tab_id } => {
                self.state
                    .go_forward(parse_id(&tab_id)?)
                    .map_err(|e| e.to_string())?;
            }

            Command::FinishLoading {
                tab_id,
                title,
                success,
            } => {
                let id = parse_id(&tab_id)?;
                self.state
                    .finish_loading(id, title, success)
                    .map_err(|e| e.to_string())?;
                // Verlauf: nur erfolgreiche Seiten und nie im Privatmodus.
                if success && !self.private_mode {
                    if let Ok(tab) = self.state.tab(id) {
                        let (url, title) = (tab.url.clone(), tab.title.clone());
                        self.library.record_visit(&url, &title, now_secs());
                        self.library_changed();
                    }
                }
            }

            Command::ToggleBookmark { tab_id } => {
                let tab = self
                    .state
                    .tab(parse_id(&tab_id)?)
                    .map_err(|e| e.to_string())?;
                let (url, title) = (tab.url.clone(), tab.title.clone());
                self.library
                    .toggle_bookmark(&url, &title, now_secs())
                    .map_err(|e| e.to_string())?;
                self.library_changed();
            }

            Command::RemoveBookmark { id } => {
                self.library
                    .remove_bookmark(&id)
                    .map_err(|e| e.to_string())?;
                self.library_changed();
            }

            Command::RemoveHistoryEntry { id } => {
                self.library
                    .remove_history(&id)
                    .map_err(|e| e.to_string())?;
                self.library_changed();
            }

            // Den Zwischenspeicher gehört der Engine; die Desktop-App leert ihn.
            Command::ClearCache => {}

            Command::PruneHistory { days } => {
                let cutoff = now_secs().saturating_sub(u64::from(days) * 86_400);
                if self.library.prune_history(cutoff) > 0 {
                    self.library_changed();
                }
            }

            Command::ClearHistory => {
                self.library.clear_history();
                self.library_changed();
            }

            Command::Suggest { query } => {
                // Im Privatmodus gibt es keine Vorschläge aus dem Verlauf (nur Lesezeichen).
                let items = self
                    .library
                    .suggest(&query, 6)
                    .into_iter()
                    .filter(|item| !self.private_mode || item.bookmarked)
                    .map(|item| SuggestionDto {
                        title: item.title,
                        url: item.url,
                        bookmarked: item.bookmarked,
                    })
                    .collect();
                return Ok(Response::Suggestions { items });
            }

            Command::GetLibrary => {
                return Ok(Response::Library {
                    history: self
                        .library
                        .history()
                        .iter()
                        .map(|entry| HistoryItemDto {
                            id: entry.id.clone(),
                            title: entry.title.clone(),
                            url: entry.url.clone(),
                            visited_at: entry.visited_at,
                        })
                        .collect(),
                    bookmarks: self
                        .library
                        .bookmarks()
                        .iter()
                        .map(|bookmark| BookmarkDto {
                            id: bookmark.id.clone(),
                            title: bookmark.title.clone(),
                            url: bookmark.url.clone(),
                            folder: bookmark.folder.clone(),
                        })
                        .collect(),
                });
            }

            Command::ImportBookmarks { html } => {
                let report = self
                    .library
                    .import_html(&html, now_secs())
                    .map_err(|error| error.to_string())?;
                if report.added > 0 {
                    self.library_changed();
                }
                return Ok(Response::Imported {
                    added: u32::try_from(report.added).unwrap_or(u32::MAX),
                    skipped: u32::try_from(report.skipped).unwrap_or(u32::MAX),
                });
            }

            Command::SetBookmarkFolder { id, folder } => {
                self.library
                    .set_bookmark_folder(&id, folder.as_deref())
                    .map_err(|error| error.to_string())?;
                self.library_changed();
            }

            // Die Datei schreibt die Desktop-App (kennt den Download-Ordner).
            Command::ExportBookmarks | Command::ExportSync { .. } => {}

            Command::ImportSync { data, passphrase } => {
                if data.len() > library::MAX_IMPORT_BYTES * 2 {
                    return Err("Datei ist zu groß".into());
                }
                let plain = secure_store::unarmor(&data)
                    .and_then(|bytes| secure_store::open_with_passphrase(&passphrase, &bytes))
                    .map_err(|error| match error {
                        secure_store::StoreError::WeakPassphrase => error.to_string(),
                        _ => "Passphrase falsch oder Datei beschädigt".to_string(),
                    })?;
                let html = String::from_utf8(plain).map_err(|_| "Datei ist beschädigt")?;
                let report = self
                    .library
                    .import_html(&html, now_secs())
                    .map_err(|error| error.to_string())?;
                if report.added > 0 {
                    self.library_changed();
                }
                return Ok(Response::Imported {
                    added: u32::try_from(report.added).unwrap_or(u32::MAX),
                    skipped: u32::try_from(report.skipped).unwrap_or(u32::MAX),
                });
            }

            Command::RevealDownload { id } => {
                // Das Anzeigen selbst übernimmt die Desktop-App (kennt den Download-Ordner).
                if !self.downloads.iter().any(|entry| entry.id == id) {
                    return Err("Download nicht gefunden".into());
                }
            }

            Command::RemoveDownload { id } => {
                self.downloads.retain(|entry| entry.id != id);
            }

            Command::ClearDownloads => {
                self.downloads
                    .retain(|entry| entry.status == DownloadStatusDto::InProgress);
            }

            Command::ClearBrowsingData => {
                self.downloads.clear();
                self.state = BrowserState::default();
                self.library.clear_history();
                self.library_revision += 1;
                if let Some(path) = &self.library_path {
                    // Löschen gilt auch im Privatmodus für das, was bereits auf der Platte liegt.
                    let _ = self.library.save_with_key(path, self.key.as_ref());
                }
                if let Some(path) = &self.session_path {
                    let _ = std::fs::remove_file(path);
                    self.saved_session = None;
                }
            }

            Command::Reload { tab_id } => {
                parse_id(&tab_id)?;
            }

            Command::SetPinned { tab_id, pinned } => {
                self.state
                    .set_pinned(parse_id(&tab_id)?, pinned)
                    .map_err(|e| e.to_string())?;
            }

            Command::SetMuted { tab_id, muted } => {
                self.state
                    .set_muted(parse_id(&tab_id)?, muted)
                    .map_err(|e| e.to_string())?;
            }

            Command::GetPasswords => return Ok(self.password_list()),
            Command::SavePassword {
                site,
                username,
                password,
            } => {
                self.change_vault(|vault, key| vault.save(key, &site, &username, &password))?;
                return Ok(self.password_list());
            }
            Command::RemovePassword { id } => {
                self.change_vault(|vault, key| vault.remove(key, &id))?;
                return Ok(self.password_list());
            }
            Command::RevealPassword { id } => {
                let entry = self.vault.as_ref().and_then(|vault| vault.get(&id));
                let entry = entry.ok_or("Eintrag nicht gefunden")?;
                return Ok(Response::Password {
                    password: entry.password.clone(),
                });
            }
            Command::GeneratePassword => {
                let password = passwords::generate(20).ok_or("Zufallszahlen nicht verfügbar")?;
                return Ok(Response::Password { password });
            }
            Command::FillPassword { .. } => {}
            Command::FindInPage { .. } => {}
            Command::CancelDownload { id } => {
                if let Some(entry) = self
                    .downloads
                    .iter_mut()
                    .find(|entry| entry.id == id && entry.status == DownloadStatusDto::InProgress)
                {
                    entry.status = DownloadStatusDto::Cancelled;
                }
            }
            Command::SetSidePanel { panel } => self.side_panel = panel,
            Command::SetRamLimit { mb } => {
                self.ram_limit_mb = mb.map(|mb| mb.clamp(512, 65_536));
                if let (false, Some(path)) = (self.private_mode, &self.ram_limit_path) {
                    let text = self
                        .ram_limit_mb
                        .map(|mb| mb.to_string())
                        .unwrap_or_default();
                    let _ = std::fs::write(path, text);
                }
            }
            Command::SetCpuLimit { percent } => {
                self.cpu_limit_percent = percent.map(|percent| percent.clamp(25, 90));
                self.write_limit("cpulimit", self.cpu_limit_percent);
            }
            Command::SetNetworkLimit { mbit } => {
                self.network_limit_mbit = mbit.map(|mbit| mbit.clamp(1, 1000));
                self.write_limit("netlimit", self.network_limit_mbit);
            }
            Command::SetGameMode { enabled } => {
                if !self.edition.allows(Feature::GameMode) {
                    return Err("Game Mode ist in dieser Edition nicht verfügbar".into());
                }
                self.game_mode.set_enabled(enabled);
            }

            Command::SetPrivateMode { enabled } => {
                // Private Tabs, ihr Zurück-Verlauf und Ausnahmen dürfen nicht ins normale
                // Surfen (und damit auf die Platte) wandern.
                if enabled && !self.private_mode {
                    self.before_private = Some(BeforePrivate {
                        state: self.state.clone(),
                        policy: self.privacy_policy.clone(),
                        blocker: self.blocker.clone(),
                    });
                } else if !enabled && let Some(before) = self.before_private.take() {
                    self.state = before.state;
                    self.privacy_policy = before.policy;
                    self.blocker = before.blocker;
                }
                self.private_mode = enabled;
            }

            Command::SetShieldsLevel { level } => {
                if !self.edition.allows(Feature::Shields) {
                    return Err("Shields sind in dieser Edition nicht verfügbar".into());
                }
                Arc::make_mut(&mut self.blocker).set_level(shields_from_dto(level));
                self.persist_settings();
            }

            Command::SetSiteShields { host, enabled } => {
                Arc::make_mut(&mut self.blocker).set_site_enabled(&host, enabled);
                self.persist_settings();
            }

            Command::SetSearchEngine { engine } => {
                self.search_engine = search_engine_from_dto(engine);
                self.persist_settings();
            }
        }

        self.state.set_game_mode(self.game_mode.is_enabled());
        self.persist();

        Ok(self.snapshot())
    }

    /// Limits liegen als reine Zahl neben `ramlimit`; im Privatmodus wird nichts geschrieben.
    fn write_limit(&self, name: &str, value: Option<impl ToString>) {
        if let (false, Some(path)) = (self.private_mode, &self.ram_limit_path) {
            let text = value.map(|value| value.to_string()).unwrap_or_default();
            let _ = std::fs::write(path.with_file_name(name), text);
        }
    }

    fn resolve(&self, input: &str) -> NavTarget {
        match resolve_input(input, self.search_engine) {
            NavTarget::Web(url) => NavTarget::Web(upgrade_to_https(&strip_tracking_params(&url))),
            other => other,
        }
    }

    fn observe(&mut self, target: &NavTarget) {
        if let NavTarget::Web(url) = target {
            self.game_mode.observe_navigation(url);
        } else if let NavTarget::Internal(_) = target {
            // Interne Seiten sind nie Spieleseiten: automatisch aktivierten Modus beenden.
            if let Ok(start) = Url::parse("https://andromeda.invalid/") {
                self.game_mode.observe_navigation(&start);
            }
        }
    }

    fn evaluate_request(
        &mut self,
        url: &str,
        source_url: &str,
        resource: &str,
    ) -> Result<Response, String> {
        let request = Url::parse(url).map_err(|e| format!("Ungültige Anfrage-URL: {e}"))?;
        let source = Url::parse(source_url).map_err(|e| format!("Ungültige Quell-URL: {e}"))?;

        let verdict =
            Arc::make_mut(&mut self.blocker).check(&request, &source, parse_resource(resource));

        Ok(match verdict {
            Verdict::Allow => Response::Verdict {
                allowed: true,
                reason: None,
            },
            Verdict::Block(reason) => Response::Verdict {
                allowed: false,
                reason: Some(
                    match reason {
                        BlockReason::Listed => "listed",
                        BlockReason::ThirdParty => "thirdParty",
                    }
                    .to_string(),
                ),
            },
        })
    }

    /// Verlauf/Lesezeichen wurden geändert: Zähler erhöhen und (außer im Privatmodus) sichern.
    fn library_changed(&mut self) {
        self.library_revision += 1;
        if self.private_mode {
            return;
        }
        if let Some(path) = &self.library_path {
            // Fehler beim Sichern dürfen den Browser nicht stören.
            let _ = self.library.save_with_key(path, self.key.as_ref());
        }
    }

    fn persist_privacy_policy(&self) {
        if self.private_mode {
            return;
        }
        if let Some(path) = &self.privacy_path {
            let _ = save_sealed(path, &*self.privacy_policy, self.key.as_ref());
        }
    }

    fn persist_settings(&self) {
        if self.private_mode {
            return;
        }
        if let Some(path) = &self.settings_path {
            let settings = SavedSettings {
                shields_level: shields_to_dto(self.blocker.level()),
                sites_without_shields: self.blocker.disabled_sites(),
                search_engine: search_engine_to_dto(self.search_engine),
            };
            let _ = save_sealed(path, &settings, self.key.as_ref());
        }
    }

    /// Sichert die Sitzung, falls sich etwas geändert hat. Ein Fehler darf den Browser nicht
    /// stören; der nächste Befehl versucht es dann erneut.
    fn persist(&mut self) {
        if self.private_mode || !self.edition.allows(Feature::SessionRestore) {
            return;
        }
        let Some(path) = &self.session_path else {
            return;
        };
        let snapshot = SessionSnapshot::from_state(&self.state);
        if self.saved_session.as_ref() == Some(&snapshot) {
            return;
        }
        if session_manager::save_with_key(path, &self.state, self.key.as_ref()).is_ok() {
            self.saved_session = Some(snapshot);
        }
    }

    fn snapshot(&self) -> Response {
        let policy = self.game_mode.resource_policy();
        let active_host = self
            .state
            .active_tab()
            .ok()
            .and_then(|tab| Url::parse(&tab.url).ok())
            .filter(|url| matches!(url.scheme(), "http" | "https"))
            .and_then(|url| url.host_str().map(str::to_string));

        Response::State(StateDto {
            side_panel: self.side_panel,
            tabs: self
                .state
                .tabs
                .iter()
                .map(|tab| TabDto {
                    heap_mb: None,
                    cpu_percent: None,
                    id: tab.id.to_string(),
                    title: tab.title.clone(),
                    url: tab.url.clone(),
                    is_active: tab.is_active,
                    is_pinned: tab.is_pinned,
                    is_muted: tab.is_muted,
                    is_sleeping: false,
                    can_go_back: tab.can_go_back,
                    can_go_forward: tab.can_go_forward,
                    is_loading: tab.navigation_state == NavigationState::Loading,
                })
                .collect(),
            active_tab_id: self.state.active_tab_id.map(|id| id.to_string()),
            game_mode_enabled: self.game_mode.is_enabled(),
            game_ram_limit_mb: if self.game_mode.is_enabled() {
                policy.memory_limit_mb
            } else {
                None
            },
            game_cpu_limit_percent: if self.game_mode.is_enabled() {
                policy.cpu_limit_percent
            } else {
                None
            },
            shields_level: shields_to_dto(self.blocker.level()),
            search_engine: search_engine_to_dto(self.search_engine),
            blocked_count: self.blocker.blocked_count(),
            blocklist_entries: network_engine::blocklist_len() as u64,
            private_mode: self.private_mode,
            ram_limit_mb: self.ram_limit_mb,
            memory_mb: None,
            cpu_limit_percent: self.cpu_limit_percent,
            network_limit_mbit: self.network_limit_mbit,
            limiters_available: cfg!(windows),
            page_blocked: None,
            unavailable_privacy: unavailable_privacy()
                .iter()
                .map(|key| key.to_string())
                .collect(),
            active_bookmarked: self
                .state
                .active_tab()
                .map(|tab| self.library.is_bookmarked(&tab.url))
                .unwrap_or(false),
            library_revision: self.library_revision,
            downloads: self.downloads.clone(),
            active_site_shields_enabled: active_host
                .as_deref()
                .map(|host| self.blocker.is_site_enabled(host)),
            active_host,
        })
    }
}

fn read_limit<T: std::str::FromStr>(sibling: Option<&std::path::Path>, name: &str) -> Option<T> {
    let text = std::fs::read_to_string(sibling?.with_file_name(name)).ok()?;
    text.trim().parse().ok()
}

/// Schalter ohne native Durchsetzung. Die Oberfläche darf sie nicht als wirksam darstellen.
fn unavailable_privacy() -> &'static [&'static str] {
    if cfg!(any(target_os = "linux", windows)) {
        &[]
    } else {
        &[
            "thirdPartyCookiesEnabled",
            "imagesEnabled",
            "adBlockingEnabled",
            "trackerBlockingEnabled",
        ]
    }
}

fn load_sealed<T: DeserializeOwned>(
    path: &Path,
    key: Option<&secure_store::Key>,
) -> Result<T, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let plaintext = match key {
        Some(key) => secure_store::open(key, &bytes).map_err(|error| error.to_string())?,
        None => bytes,
    };
    serde_json::from_slice(&plaintext).map_err(|error| error.to_string())
}

fn save_sealed<T: Serialize>(
    path: &Path,
    value: &T,
    key: Option<&secure_store::Key>,
) -> Result<(), String> {
    let plaintext = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    let bytes = match key {
        Some(key) => secure_store::seal(key, &plaintext).map_err(|error| error.to_string())?,
        None => plaintext,
    };
    secure_store::write_atomic_private(path, &bytes).map_err(|error| error.to_string())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn parse_id(value: &str) -> Result<Uuid, String> {
    Uuid::parse_str(value).map_err(|_| format!("Ungültige Tab-ID: {value}"))
}

fn parse_resource(value: &str) -> ResourceType {
    match value {
        "document" => ResourceType::Document,
        "script" => ResourceType::Script,
        "image" => ResourceType::Image,
        "stylesheet" => ResourceType::Stylesheet,
        "subdocument" => ResourceType::Subdocument,
        "xhr" => ResourceType::Xhr,
        _ => ResourceType::Other,
    }
}

fn shields_from_dto(level: ShieldsLevelDto) -> ShieldsLevel {
    match level {
        ShieldsLevelDto::Off => ShieldsLevel::Off,
        ShieldsLevelDto::Standard => ShieldsLevel::Standard,
        ShieldsLevelDto::Strict => ShieldsLevel::Strict,
    }
}

fn shields_to_dto(level: ShieldsLevel) -> ShieldsLevelDto {
    match level {
        ShieldsLevel::Off => ShieldsLevelDto::Off,
        ShieldsLevel::Standard => ShieldsLevelDto::Standard,
        ShieldsLevel::Strict => ShieldsLevelDto::Strict,
    }
}

fn search_engine_from_dto(engine: SearchEngineDto) -> SearchEngine {
    match engine {
        SearchEngineDto::DuckDuckGo => SearchEngine::DuckDuckGo,
        SearchEngineDto::Brave => SearchEngine::Brave,
        SearchEngineDto::Google => SearchEngine::Google,
        SearchEngineDto::Bing => SearchEngine::Bing,
    }
}

fn search_engine_to_dto(engine: SearchEngine) -> SearchEngineDto {
    match engine {
        SearchEngine::DuckDuckGo => SearchEngineDto::DuckDuckGo,
        SearchEngine::Brave => SearchEngineDto::Brave,
        SearchEngine::Google => SearchEngineDto::Google,
        SearchEngine::Bing => SearchEngineDto::Bing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_of(response: Response) -> StateDto {
        match response {
            Response::State(state) => state,
            other => panic!("State erwartet, bekam {other:?}"),
        }
    }

    fn host() -> Host {
        Host::new(None, Edition::Free)
    }

    fn active_id(host: &mut Host) -> String {
        state_of(host.handle(Command::GetState))
            .active_tab_id
            .unwrap()
    }

    #[test]
    fn cpu_and_network_limits_are_clamped_and_restored() {
        let dir = std::env::temp_dir().join(format!("andromeda-limits-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let session = dir.join("session.json");
        let mut first = Host::new(Some(session.clone()), Edition::Free);
        state_of(first.handle(Command::SetCpuLimit { percent: Some(1) }));
        state_of(first.handle(Command::SetNetworkLimit { mbit: Some(20) }));
        let mut second = Host::new(Some(session.clone()), Edition::Free);
        let state = state_of(second.handle(Command::GetState));
        assert_eq!(state.cpu_limit_percent, Some(25));
        assert_eq!(state.network_limit_mbit, Some(20));
        state_of(second.handle(Command::SetCpuLimit { percent: None }));
        let mut third = Host::new(Some(session), Edition::Free);
        assert_eq!(
            state_of(third.handle(Command::GetState)).cpu_limit_percent,
            None
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ram_limit_is_clamped_and_restored() {
        let dir = std::env::temp_dir().join(format!("andromeda-ram-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let session = dir.join("session.json");
        let mut first = Host::new(Some(session.clone()), Edition::Free);
        let state = state_of(first.handle(Command::SetRamLimit { mb: Some(1) }));
        assert_eq!(state.ram_limit_mb, Some(512));
        let mut second = Host::new(Some(session), Edition::Free);
        let state = state_of(second.handle(Command::GetState));
        assert_eq!(state.ram_limit_mb, Some(512));
        let state = state_of(second.handle(Command::SetRamLimit { mb: None }));
        assert_eq!(state.ram_limit_mb, None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn privacy_policy_is_encrypted_and_restored() {
        let dir = std::env::temp_dir().join(format!("andromeda-privacy-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("privacy.json");
        let key = secure_store::Key::generate().unwrap();
        let mut policy = PrivacyPolicy::default();
        policy.global.javascript_enabled = false;
        let site = Url::parse("https://trusted.example/path").unwrap();
        policy
            .set_site_overrides(
                &site,
                Some(SitePrivacyOverrides {
                    camera_enabled: Some(true),
                    ..Default::default()
                }),
            )
            .unwrap();

        save_sealed(&path, &policy, Some(&key)).unwrap();
        let stored = std::fs::read(&path).unwrap();
        assert!(stored.starts_with(b"ANDV1"));
        assert!(
            !stored
                .windows("trusted.example".len())
                .any(|part| part == b"trusted.example")
        );
        assert_eq!(
            load_sealed::<PrivacyPolicy>(&path, Some(&key)).unwrap(),
            policy
        );

        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn navigate_resolves_cleans_and_upgrades() {
        let mut host = host();
        let id = active_id(&mut host);

        let state = state_of(host.handle(Command::Navigate {
            tab_id: id,
            input: "http://shop.test/p?id=1&utm_source=ad".into(),
        }));

        assert_eq!(state.tabs[0].url, "https://shop.test/p?id=1");
        assert!(state.tabs[0].is_loading);
    }

    #[test]
    fn plain_text_navigates_to_selected_search_engine() {
        let mut host = host();
        host.handle(Command::SetSearchEngine {
            engine: SearchEngineDto::Brave,
        });
        let id = active_id(&mut host);

        let state = state_of(host.handle(Command::Navigate {
            tab_id: id,
            input: "rust lernen".into(),
        }));

        assert!(
            state.tabs[0]
                .url
                .starts_with("https://search.brave.com/search?q=")
        );
    }

    #[test]
    fn game_site_enables_game_mode_automatically() {
        let mut host = host();
        let id = active_id(&mut host);

        let on = state_of(host.handle(Command::Navigate {
            tab_id: id.clone(),
            input: "poki.com".into(),
        }));
        assert!(on.game_mode_enabled);
        assert_eq!(on.game_ram_limit_mb, Some(4096));

        let off = state_of(host.handle(Command::Navigate {
            tab_id: id,
            input: "example.com".into(),
        }));
        assert!(!off.game_mode_enabled);
        assert_eq!(off.game_ram_limit_mb, None);
    }

    #[test]
    fn shields_fail_closed_only_in_strict_mode() {
        let mut host = host();

        assert!(
            !host.shields_fail_closed(),
            "Standardmodus bleibt kompatibel"
        );

        host.handle(Command::SetShieldsLevel {
            level: ShieldsLevelDto::Strict,
        });
        assert!(
            host.shields_fail_closed(),
            "Strikt muss bei Filterfehlern sperren"
        );

        host.handle(Command::SetShieldsLevel {
            level: ShieldsLevelDto::Off,
        });
        assert!(
            !host.shields_fail_closed(),
            "Aus darf nicht als strikt gelten"
        );

        host.handle(Command::SetShieldsLevel {
            level: ShieldsLevelDto::Standard,
        });
        assert!(
            !host.shields_fail_closed(),
            "Standard darf nicht als strikt gelten"
        );
    }

    #[test]
    fn requests_are_blocked_and_counted() {
        let mut host = host();

        let response = host.handle(Command::EvaluateRequest {
            url: "https://ads.doubleclick.net/x.js".into(),
            source_url: "https://news.test/".into(),
            resource: "script".into(),
        });

        assert_eq!(
            response,
            Response::Verdict {
                allowed: false,
                reason: Some("listed".into())
            }
        );
        assert_eq!(state_of(host.handle(Command::GetState)).blocked_count, 1);
    }

    #[test]
    fn shields_can_be_disabled_per_site() {
        let mut host = host();
        host.handle(Command::SetSiteShields {
            host: "news.test".into(),
            enabled: false,
        });

        let response = host.handle(Command::EvaluateRequest {
            url: "https://doubleclick.net/x.js".into(),
            source_url: "https://news.test/".into(),
            resource: "script".into(),
        });

        assert_eq!(
            response,
            Response::Verdict {
                allowed: true,
                reason: None
            }
        );
    }

    #[test]
    fn state_reports_active_host_and_site_shields() {
        let mut host = host();
        let id = active_id(&mut host);

        let start = state_of(host.handle(Command::GetState));
        assert_eq!(start.active_host, None);
        assert_eq!(start.active_site_shields_enabled, None);

        host.handle(Command::Navigate {
            tab_id: id,
            input: "https://www.news.test/a".into(),
        });
        host.handle(Command::SetSiteShields {
            host: "www.news.test".into(),
            enabled: false,
        });
        let state = state_of(host.handle(Command::GetState));

        assert_eq!(state.active_host.as_deref(), Some("www.news.test"));
        assert_eq!(state.active_site_shields_enabled, Some(false));
    }

    #[test]
    fn invalid_ids_and_urls_yield_errors() {
        let mut host = host();

        assert!(matches!(
            host.handle(Command::CloseTab {
                tab_id: "kaputt".into()
            }),
            Response::Error { .. }
        ));
        assert!(matches!(
            host.handle(Command::EvaluateRequest {
                url: "kein url".into(),
                source_url: "https://a.test".into(),
                resource: "script".into(),
            }),
            Response::Error { .. }
        ));
    }

    #[test]
    fn tab_lifecycle_and_history_over_ipc() {
        let mut host = host();
        let first = active_id(&mut host);

        let state = state_of(host.handle(Command::CreateTab {
            url: Some("example.com".into()),
        }));
        assert_eq!(state.tabs.len(), 2);
        let second = state.active_tab_id.unwrap();
        assert_ne!(first, second);

        host.handle(Command::Navigate {
            tab_id: second.clone(),
            input: "example.org".into(),
        });
        let back = state_of(host.handle(Command::GoBack {
            tab_id: second.clone(),
        }));
        assert_eq!(back.tabs[1].url, "https://example.com/");

        let closed = state_of(host.handle(Command::CloseTab { tab_id: second }));
        assert_eq!(closed.tabs.len(), 1);
    }

    #[test]
    fn leaving_private_mode_discards_private_tabs_and_policy_changes() {
        let dir = std::env::temp_dir().join(format!("andromeda-leak-{}", Uuid::new_v4()));
        let path = dir.join("session.json");
        let mut host = Host::new(Some(path.clone()), Edition::default());
        let id = active_id(&mut host);
        host.handle(Command::Navigate {
            tab_id: id.clone(),
            input: "https://vorher.example/".into(),
        });
        let before = host.privacy_policy.clone();

        host.handle(Command::SetPrivateMode { enabled: true });
        // Erneutes Einschalten darf den gemerkten Stand nicht überschreiben.
        host.handle(Command::Navigate {
            tab_id: id.clone(),
            input: "https://geheim.example/".into(),
        });
        host.handle(Command::SetPrivateMode { enabled: true });
        host.handle(Command::CreateTab {
            url: Some("https://geheim-zwei.example/".into()),
        });
        let mut settings = before.global.clone();
        settings.javascript_enabled = false;
        host.handle(Command::SetGlobalPrivacySettings { settings });
        host.handle(Command::SetPrivateMode { enabled: false });

        let state = state_of(host.handle(Command::GetState));
        assert_eq!(state.tabs.len(), 1);
        assert_eq!(state.tabs[0].url, "https://vorher.example/");
        assert_eq!(host.privacy_policy, before);
        host.handle(Command::Navigate {
            tab_id: id,
            input: "https://danach.example/".into(),
        });
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(!saved.contains("geheim"), "{saved}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shields_and_search_engine_survive_a_restart_but_not_private_mode() {
        let dir = std::env::temp_dir().join(format!("andromeda-settings-{}", Uuid::new_v4()));
        let session = dir.join("session.json");
        let mut first = Host::new(Some(session.clone()), Edition::default());
        first.handle(Command::SetShieldsLevel {
            level: ShieldsLevelDto::Strict,
        });
        first.handle(Command::SetSiteShields {
            host: "news.test".into(),
            enabled: false,
        });
        first.handle(Command::SetSearchEngine {
            engine: SearchEngineDto::Brave,
        });
        first.handle(Command::SetPrivateMode { enabled: true });
        first.handle(Command::SetSiteShields {
            host: "geheim.test".into(),
            enabled: false,
        });
        first.handle(Command::SetPrivateMode { enabled: false });
        // Erst dieser Befehl schreibt wieder; die private Ausnahme darf nicht dabei sein.
        first.handle(Command::SetSiteShields {
            host: "shop.test".into(),
            enabled: false,
        });

        let mut second = Host::new(Some(session), Edition::default());
        let state = state_of(second.handle(Command::GetState));
        assert_eq!(state.shields_level, ShieldsLevelDto::Strict);
        assert_eq!(state.search_engine, SearchEngineDto::Brave);
        assert_eq!(second.blocker.disabled_sites(), ["news.test", "shop.test"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn session_is_only_written_when_it_changed() {
        let dir = std::env::temp_dir().join(format!("andromeda-write-{}", Uuid::new_v4()));
        let path = dir.join("session.json");
        let mut host = Host::new(Some(path.clone()), Edition::default());
        visit(&mut host, "https://a.example/", "Seite A");
        std::fs::remove_file(&path).unwrap();
        host.handle(Command::SetSidePanel { panel: None });
        assert!(!path.exists());
        visit(&mut host, "https://b.example/", "Seite B");
        assert!(path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn request_filter_decides_while_the_host_is_busy() {
        let mut host = host();
        let page = Url::parse("https://news.test/").unwrap();
        let tracker = Url::parse("https://doubleclick.net/x.js").unwrap();
        let before = host.request_filter();
        assert!(before.blocks(Some(&page), &tracker, false, true));
        host.handle(Command::SetSiteShields {
            host: "news.test".into(),
            enabled: false,
        });
        assert!(before.blocks(Some(&page), &tracker, false, true));
        assert!(
            !host
                .request_filter()
                .blocks(Some(&page), &tracker, false, true)
        );
    }

    #[test]
    fn private_mode_writes_nothing_to_disk() {
        let dir = std::env::temp_dir().join(format!("andromeda-private-{}", Uuid::new_v4()));
        let path = dir.join("session.json");
        let mut host = Host::new(Some(path.clone()), Edition::default());

        host.handle(Command::SetPrivateMode { enabled: true });
        let id = active_id(&mut host);
        host.handle(Command::Navigate {
            tab_id: id,
            input: "https://geheim.example/".into(),
        });

        assert!(state_of(host.handle(Command::GetState)).private_mode);
        assert!(
            !path.exists(),
            "im Privatmodus darf keine Sitzungsdatei entstehen"
        );

        host.handle(Command::SetPrivateMode { enabled: false });
        let id = active_id(&mut host);
        host.handle(Command::Navigate {
            tab_id: id,
            input: "https://normal.example/".into(),
        });
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn clear_browsing_data_resets_tabs_and_deletes_session_file() {
        let dir = std::env::temp_dir().join(format!("andromeda-clear-{}", Uuid::new_v4()));
        let path = dir.join("session.json");
        let mut host = Host::new(Some(path.clone()), Edition::default());
        let id = active_id(&mut host);
        host.handle(Command::Navigate {
            tab_id: id,
            input: "https://vertraulich.example/".into(),
        });
        host.handle(Command::CreateTab { url: None });
        assert!(path.exists());

        let state = state_of(host.handle(Command::ClearBrowsingData));
        assert_eq!(state.tabs.len(), 1);
        assert!(!state.tabs[0].url.contains("vertraulich"));
        assert!(
            !path.exists()
                || !std::fs::read_to_string(&path)
                    .unwrap()
                    .contains("vertraulich")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reload_validates_tab_id() {
        let mut host = host();
        assert!(matches!(
            host.handle(Command::Reload {
                tab_id: "kaputt".into()
            }),
            Response::Error { .. }
        ));
        let id = active_id(&mut host);
        assert!(matches!(
            host.handle(Command::Reload { tab_id: id }),
            Response::State(_)
        ));
    }

    fn library_of(
        response: Response,
    ) -> (
        Vec<ipc_contract::HistoryItemDto>,
        Vec<ipc_contract::BookmarkDto>,
    ) {
        match response {
            Response::Library { history, bookmarks } => (history, bookmarks),
            other => panic!("Bibliothek erwartet, bekam {other:?}"),
        }
    }

    fn visit(host: &mut Host, url: &str, title: &str) -> String {
        let id = active_id(host);
        host.handle(Command::Navigate {
            tab_id: id.clone(),
            input: url.into(),
        });
        host.handle(Command::FinishLoading {
            tab_id: id.clone(),
            title: title.into(),
            success: true,
        });
        id
    }

    #[test]
    fn history_and_bookmarks_flow_over_ipc() {
        let mut host = host();
        let id = visit(&mut host, "https://a.example/", "Seite A");

        let (history, bookmarks) = library_of(host.handle(Command::GetLibrary));
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].title, "Seite A");
        assert!(bookmarks.is_empty());
        assert!(!state_of(host.handle(Command::GetState)).active_bookmarked);

        let revision = state_of(host.handle(Command::GetState)).library_revision;
        host.handle(Command::ToggleBookmark { tab_id: id.clone() });
        let state = state_of(host.handle(Command::GetState));
        assert!(state.active_bookmarked);
        assert!(state.library_revision > revision);

        let (_, bookmarks) = library_of(host.handle(Command::GetLibrary));
        assert_eq!(bookmarks[0].url, "https://a.example/");
        host.handle(Command::RemoveBookmark {
            id: bookmarks[0].id.clone(),
        });
        assert!(!state_of(host.handle(Command::GetState)).active_bookmarked);

        let (history, _) = library_of(host.handle(Command::GetLibrary));
        host.handle(Command::RemoveHistoryEntry {
            id: history[0].id.clone(),
        });
        assert!(library_of(host.handle(Command::GetLibrary)).0.is_empty());
        assert!(matches!(
            host.handle(Command::RemoveHistoryEntry { id: "nein".into() }),
            Response::Error { .. }
        ));
    }

    #[test]
    fn failed_loads_and_start_page_are_not_recorded() {
        let mut host = host();
        let id = active_id(&mut host);
        // Startseite (andromeda://start) wird nie gespeichert.
        host.handle(Command::FinishLoading {
            tab_id: id.clone(),
            title: "Start".into(),
            success: true,
        });
        assert!(library_of(host.handle(Command::GetLibrary)).0.is_empty());

        // Gescheiterte Ladevorgänge ebenso wenig.
        host.handle(Command::Navigate {
            tab_id: id.clone(),
            input: "https://kaputt.example/".into(),
        });
        host.handle(Command::FinishLoading {
            tab_id: id,
            title: "x".into(),
            success: false,
        });
        assert!(library_of(host.handle(Command::GetLibrary)).0.is_empty());
    }

    #[test]
    fn private_mode_records_no_history_and_writes_no_library_file() {
        let dir = std::env::temp_dir().join(format!("andromeda-privlib-{}", Uuid::new_v4()));
        let mut host = Host::new(Some(dir.join("session.json")), Edition::default());
        host.handle(Command::SetPrivateMode { enabled: true });
        visit(&mut host, "https://geheim.example/", "Geheim");
        assert!(library_of(host.handle(Command::GetLibrary)).0.is_empty());
        assert!(!dir.join("library.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn library_survives_restart_and_clear_data_wipes_history_but_keeps_bookmarks() {
        let dir = std::env::temp_dir().join(format!("andromeda-lib-restart-{}", Uuid::new_v4()));
        let path = dir.join("session.json");
        let mut host = Host::new(Some(path.clone()), Edition::default());
        let id = visit(&mut host, "https://a.example/", "A");
        host.handle(Command::ToggleBookmark { tab_id: id });

        let mut host = Host::new(Some(path.clone()), Edition::default());
        let (history, bookmarks) = library_of(host.handle(Command::GetLibrary));
        assert_eq!((history.len(), bookmarks.len()), (1, 1));

        host.handle(Command::ClearBrowsingData);
        let mut host = Host::new(Some(path), Edition::default());
        let (history, bookmarks) = library_of(host.handle(Command::GetLibrary));
        assert_eq!((history.len(), bookmarks.len()), (0, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn downloads_are_checked_listed_and_cleared() {
        let mut host = host();
        let web = Url::parse("https://a.example/x/setup.exe").unwrap();

        assert!(
            host.begin_download(&Url::parse("file:///etc/passwd").unwrap(), "p")
                .is_none()
        );
        let (id, name) = host.begin_download(&web, "../../setup.exe").unwrap();
        assert_eq!(name, "setup.exe");

        let state = state_of(host.handle(Command::GetState));
        assert_eq!(state.downloads.len(), 1);
        assert!(state.downloads[0].dangerous);
        assert_eq!(state.downloads[0].status, DownloadStatusDto::InProgress);

        host.finish_download(&id, true, Some("setup (1).exe".into()));
        let state = state_of(host.handle(Command::GetState));
        assert_eq!(state.downloads[0].status, DownloadStatusDto::Done);
        assert_eq!(state.downloads[0].file_name, "setup (1).exe");

        let (running, _) = host.begin_download(&web, "laeuft.zip").unwrap();
        host.handle(Command::ClearDownloads);
        let state = state_of(host.handle(Command::GetState));
        assert_eq!(state.downloads.len(), 1, "laufende Downloads bleiben");
        host.handle(Command::RemoveDownload { id: running });
        assert!(
            state_of(host.handle(Command::GetState))
                .downloads
                .is_empty()
        );
    }

    #[test]
    fn suggestions_come_over_ipc_and_hide_history_in_private_mode() {
        let mut host = host();
        let id = visit(&mut host, "https://poki.com/", "Poki Spiele");
        host.handle(Command::ToggleBookmark { tab_id: id });
        visit_new_tab(&mut host, "https://pokemon.example/", "Pokemon");

        let Response::Suggestions { items } = host.handle(Command::Suggest {
            query: "pok".into(),
        }) else {
            panic!("Vorschläge erwartet");
        };
        assert_eq!(items.len(), 2);

        host.handle(Command::SetPrivateMode { enabled: true });
        let Response::Suggestions { items } = host.handle(Command::Suggest {
            query: "pok".into(),
        }) else {
            panic!("Vorschläge erwartet");
        };
        assert_eq!(items.len(), 1, "im Privatmodus nur Lesezeichen");
        assert!(items[0].bookmarked);
    }

    fn visit_new_tab(host: &mut Host, url: &str, title: &str) {
        host.handle(Command::CreateTab { url: None });
        visit(host, url, title);
    }

    #[test]
    fn session_is_restored_from_disk() {
        let path = std::env::temp_dir().join(format!("andromeda-host-{}.json", Uuid::new_v4()));

        let mut first = Host::new(Some(path.clone()), Edition::Free);
        first.handle(Command::CreateTab {
            url: Some("example.com".into()),
        });
        drop(first);

        let mut second = Host::new(Some(path.clone()), Edition::Free);
        let state = state_of(second.handle(Command::GetState));
        let _ = std::fs::remove_file(&path);

        assert_eq!(state.tabs.len(), 2);
        assert_eq!(state.tabs[1].url, "https://example.com/");
    }

    #[test]
    fn session_and_library_are_encrypted_on_disk_and_legacy_is_migrated() {
        let dir = std::env::temp_dir().join(format!("andv-host-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let session = dir.join("session.json");
        let key = || Some(secure_store::Key::from_bytes([7u8; 32]));

        // Alte Klartext-Sitzung.
        let mut plain = Host::new(Some(session.clone()), Edition::Free);
        plain.handle(Command::CreateTab {
            url: Some("https://geheim-klartext.example/".into()),
        });
        assert!(
            std::fs::read_to_string(&session)
                .unwrap()
                .contains("geheim-klartext")
        );

        // Mit Schlüssel: wird gelesen und beim nächsten Speichern verschlüsselt.
        let mut host = Host::with_key(Some(session.clone()), Edition::Free, key());
        assert!(
            host.state
                .tabs
                .iter()
                .any(|t| t.url.contains("geheim-klartext"))
        );
        host.handle(Command::CreateTab {
            url: Some("https://geheim-neu.example/".into()),
        });
        let raw = std::fs::read(&session).unwrap();
        assert!(raw.starts_with(b"ANDV1"));
        assert!(!raw.windows(6).any(|w| w == b"geheim"));

        // Neustart mit demselben Schlüssel stellt alles wieder her.
        let again = Host::with_key(Some(session), Edition::Free, key());
        assert!(
            again
                .state
                .tabs
                .iter()
                .any(|t| t.url.contains("geheim-neu"))
        );

        // Auch die Bibliothek wird nur verschlüsselt geschrieben.
        host.handle(Command::ClearHistory);
        let lib_raw = std::fs::read(dir.join("library.json")).unwrap();
        assert!(lib_raw.starts_with(b"ANDV1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn passwords_need_a_key_and_fill_only_the_exact_origin() {
        let save = Command::SavePassword {
            site: "example.com".into(),
            username: "rico".into(),
            password: "geheim".into(),
        };
        let mut without_key = Host::new(None, Edition::Free);
        assert!(matches!(
            without_key.handle(save.clone()),
            Response::Error { .. }
        ));

        let dir = std::env::temp_dir().join(format!("andv-host-pw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut host = Host::with_key(
            Some(dir.join("session.json")),
            Edition::Free,
            Some(secure_store::Key::generate().unwrap()),
        );
        let Response::Passwords { items, available } = host.handle(save) else {
            panic!("Liste erwartet");
        };
        assert!(available);
        let id = items[0].id.clone();
        let page = |url: &str| Url::parse(url).unwrap();
        assert!(
            host.credentials_for(&id, &page("https://example.com/login"))
                .is_some()
        );
        for other in [
            "http://example.com/",
            "https://www.example.com/",
            "https://example.com.evil.test/",
            "https://example.com:8443/",
        ] {
            assert!(host.credentials_for(&id, &page(other)).is_none(), "{other}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cancelled_download_stays_cancelled() {
        let mut host = Host::new(None, Edition::Free);
        let url = Url::parse("https://example.com/a.zip").unwrap();
        let (id, _) = host.begin_download(&url, "a.zip").unwrap();
        host.download_progress(&id, 10, Some(100));
        let state = state_of(host.handle(Command::CancelDownload { id: id.clone() }));
        assert_eq!(state.downloads[0].status, DownloadStatusDto::Cancelled);
        assert_eq!(state.downloads[0].received_bytes, 10);
        host.finish_download(&id, false, None);
        let state = state_of(host.handle(Command::GetState));
        assert_eq!(state.downloads[0].status, DownloadStatusDto::Cancelled);
    }

    #[test]
    fn reveal_download_only_for_known_finished_entries() {
        let mut host = host();
        let (id, _) = host
            .begin_download(&Url::parse("https://example.com/a.zip").unwrap(), "a.zip")
            .unwrap();
        assert!(host.finished_download_name(&id).is_none(), "läuft noch");
        assert!(matches!(
            host.handle(Command::RevealDownload { id: id.clone() }),
            Response::State(_)
        ));
        host.finish_download(&id, true, Some("a.zip".into()));
        assert_eq!(host.finished_download_name(&id).as_deref(), Some("a.zip"));
        assert!(matches!(
            host.handle(Command::RevealDownload { id: "nope".into() }),
            Response::Error { .. }
        ));
        host.finish_download(&id, false, None);
        assert!(host.finished_download_name(&id).is_none(), "fehlgeschlagen");
    }

    #[test]
    fn sync_file_needs_the_right_passphrase_and_adds_only_bookmarks() {
        let html =
            "<DL><DT><A HREF=\"https://sync.test/\">S</A><DT><A HREF=\"javascript:1\">x</A></DL>";
        let sealed = secure_store::seal_with_passphrase("passphrase-1", html.as_bytes()).unwrap();
        let data = secure_store::armor(&sealed);
        let mut host = host();
        for (data, phrase) in [
            (data.clone(), "falsche-phrase"),
            (data.clone(), "kurz"),
            ("kein-base64!".to_string(), "passphrase-1"),
            (secure_store::armor(html.as_bytes()), "passphrase-1"),
        ] {
            assert!(matches!(
                host.handle(Command::ImportSync {
                    data,
                    passphrase: phrase.into()
                }),
                Response::Error { .. }
            ));
        }
        let Response::Imported { added, skipped } = host.handle(Command::ImportSync {
            data,
            passphrase: "passphrase-1".into(),
        }) else {
            panic!("Importbericht erwartet");
        };
        assert_eq!((added, skipped), (1, 1));
    }

    #[test]
    fn bookmark_import_over_ipc_reports_and_persists_revision() {
        let mut host = host();
        let before = state_of(host.handle(Command::GetState)).library_revision;
        let Response::Imported { added, skipped } = host.handle(Command::ImportBookmarks {
            html:
                "<DL><DT><A HREF=\"https://i.test/\">I</A><DT><A HREF=\"javascript:1\">x</A></DL>"
                    .into(),
        }) else {
            panic!("Importbericht erwartet");
        };
        assert_eq!((added, skipped), (1, 1));
        assert!(state_of(host.handle(Command::GetState)).library_revision > before);
        assert!(matches!(
            host.handle(Command::ImportBookmarks {
                html: "x".repeat(6 * 1024 * 1024)
            }),
            Response::Error { .. }
        ));
    }
}
