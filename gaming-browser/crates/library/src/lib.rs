#![forbid(unsafe_code)]
//! Verlauf und Lesezeichen. Reine Daten + Speicherung, ohne Oberfläche.
//!
//! Datenschutz: nur http(s)-Adressen, harte Obergrenzen, Datei nur für den Besitzer lesbar
//! (Unix `0600`), atomares Schreiben. Im Privatmodus ruft der Host `record_visit`/`save` nicht auf.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;
use uuid::Uuid;

pub const MAX_HISTORY: usize = 5_000;
pub const MAX_BOOKMARKS: usize = 2_000;
pub const MAX_FOLDER_CHARS: usize = 60;
/// Verschachtelte Ordner werden als Pfad „A / B“ gespeichert (höchstens so viele Ebenen).
pub const MAX_FOLDER_DEPTH: usize = 4;
const FOLDER_SEP: &str = " / ";
/// Größte akzeptierte Importdatei (Text).
pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_TITLE_CHARS: usize = 200;
pub const MAX_URL_CHARS: usize = 2_048;
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("Ein-/Ausgabefehler: {0}")]
    Io(#[from] std::io::Error),
    #[error("Ungültiges Dateiformat: {0}")]
    Format(#[from] serde_json::Error),
    #[error("Dateiversion {0} wird nicht unterstützt")]
    Version(u32),
    #[error("Datei ist zu groß")]
    TooLarge,
    #[error("Verschlüsselung: {0}")]
    Crypto(#[from] secure_store::StoreError),
    #[error("Nur Webadressen (http/https) können gespeichert werden")]
    UnsupportedUrl,
    #[error("Zu viele Lesezeichen")]
    TooManyBookmarks,
    #[error("Eintrag nicht gefunden")]
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub title: String,
    pub url: String,
    /// Sekunden seit 1970 (UTC).
    pub visited_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub url: String,
    pub created_at: u64,
    /// Ordnername (einstufig); `None` = ohne Ordner.
    #[serde(default)]
    pub folder: Option<String>,
}

/// Ein Vorschlag für die Adressleiste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub title: String,
    pub url: String,
    pub bookmarked: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    /// Neueste zuerst.
    history: Vec<HistoryEntry>,
    /// Neueste zuerst.
    bookmarks: Vec<Bookmark>,
}

#[derive(Serialize, Deserialize)]
struct FileFormat {
    version: u32,
    #[serde(flatten)]
    library: Library,
}

/// Prüft und normalisiert eine Adresse für die Ablage (ohne Fragment).
fn clean_url(url: &str) -> Result<String, LibraryError> {
    if url.len() > MAX_URL_CHARS {
        return Err(LibraryError::UnsupportedUrl);
    }
    let mut parsed = Url::parse(url).map_err(|_| LibraryError::UnsupportedUrl)?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(LibraryError::UnsupportedUrl);
    }
    parsed.set_fragment(None);
    // Zugangsdaten in der Adresse dürfen nie gespeichert werden.
    let _ = parsed.set_username("");
    let _ = parsed.set_password(None);
    Ok(parsed.to_string())
}

fn clean_title(title: &str, url: &str) -> String {
    let trimmed: String = title.trim().chars().take(MAX_TITLE_CHARS).collect();
    if trimmed.is_empty() {
        url.chars().take(MAX_TITLE_CHARS).collect()
    } else {
        trimmed
    }
}

/// Ordnernamen: ohne Steuerzeichen, Leerraum zusammengefasst, begrenzt; leer = kein Ordner.
fn clean_folder(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_FOLDER_CHARS)
        .collect();
    let cleaned = cleaned.trim().to_string();
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Eingabe „A/B/C“ (auch „A / B“) wird zum Ordnerpfad; leere Teile entfallen, Tiefe begrenzt.
fn clean_folder_path(input: &str) -> Option<String> {
    let parts: Vec<String> = input
        .split('/')
        .filter_map(clean_folder)
        .take(MAX_FOLDER_DEPTH)
        .collect();
    (!parts.is_empty()).then(|| parts.join(FOLDER_SEP))
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Ergebnis eines Imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportReport {
    pub added: usize,
    /// Doppelt, ungültige Adresse, Limit erreicht.
    pub skipped: usize,
}

/// Löst die gängigen HTML-Entitäten auf (alles andere bleibt Text; nie HTML-Ausgabe).
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name
                    .strip_prefix('#')
                    .and_then(|num| {
                        num.strip_prefix(['x', 'X']).map_or_else(
                            || num.parse().ok(),
                            |hex| u32::from_str_radix(hex, 16).ok(),
                        )
                    })
                    .and_then(char::from_u32),
            };
            ch.map(|ch| (ch, end))
        });
        match decoded {
            Some((ch, end)) => {
                out.push(ch);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Wert eines Attributs (`href="…"`, `'…'` oder ohne Anführungszeichen) aus einem Tag-Inneren.
fn attribute<'a>(tag: &'a str, lower: &str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let start = from + found;
        from = start + name.len();
        let before_ok = start == 0 || lower.as_bytes()[start - 1].is_ascii_whitespace();
        let rest = lower[from..].trim_start();
        if !before_ok || !rest.starts_with('=') {
            continue;
        }
        let value_start = tag.len() - rest.len() + 1;
        let value = tag[value_start..].trim_start();
        return match value.chars().next()? {
            quote @ ('"' | '\'') => {
                let inner = &value[1..];
                inner.find(quote).map(|end| &inner[..end])
            }
            _ => Some(
                value
                    .split(|c: char| c.is_whitespace())
                    .next()
                    .unwrap_or(""),
            ),
        };
    }
    None
}

impl Library {
    /// Importiert Lesezeichen aus einer Netscape-HTML-Datei (Export von Chrome, Firefox, Brave …).
    /// Kein DOM, kein Skript: nur `<A HREF>`, `<H3>` und `<DL>` werden gelesen; Titel und Namen
    /// werden bereinigt, Adressen müssen gültiges http(s) sein. Verschachtelte Ordner werden
    /// auf den innersten Namen abgeflacht. Vorhandene Adressen werden nicht doppelt angelegt.
    pub fn import_html(&mut self, html: &str, now: u64) -> Result<ImportReport, LibraryError> {
        if html.len() > MAX_IMPORT_BYTES {
            return Err(LibraryError::TooLarge);
        }
        let lower = html.to_ascii_lowercase();
        let mut report = ImportReport::default();
        let mut folders: Vec<Option<String>> = vec![None];
        let mut pending_folder: Option<String> = None;
        let mut position = 0;

        while let Some(open) = lower[position..].find('<') {
            let tag_start = position + open;
            let Some(close) = lower[tag_start..].find('>') else {
                break;
            };
            let tag_end = tag_start + close;
            let inner = &html[tag_start + 1..tag_end];
            let inner_lower = &lower[tag_start + 1..tag_end];
            position = tag_end + 1;
            let name = inner_lower
                .split(|c: char| c.is_whitespace() || c == '/')
                .find(|part| !part.is_empty())
                .unwrap_or("");

            match name {
                "h3" if !inner_lower.starts_with('/') => {
                    let text_end = lower[position..]
                        .find("</h3")
                        .map_or(html.len(), |e| position + e);
                    // „/“ im Namen würde den Pfad verfälschen.
                    pending_folder =
                        clean_folder(&decode_entities(&html[position..text_end]).replace('/', "-"));
                    position = text_end;
                }
                "dl" if !inner_lower.starts_with('/') => {
                    let current = folders.last().cloned().flatten();
                    let next = match (current, pending_folder.take()) {
                        (Some(parent), Some(child)) => {
                            if parent.split(FOLDER_SEP).count() < MAX_FOLDER_DEPTH {
                                Some(format!("{parent}{FOLDER_SEP}{child}"))
                            } else {
                                Some(parent)
                            }
                        }
                        (parent, child) => child.or(parent),
                    };
                    folders.push(next);
                }
                "dl" => {
                    if folders.len() > 1 {
                        folders.pop();
                    }
                }
                "a" if !inner_lower.starts_with('/') => {
                    let text_end = lower[position..]
                        .find("</a")
                        .map_or(html.len(), |e| position + e);
                    let title_raw = &html[position..text_end];
                    position = text_end;
                    let href = attribute(inner, inner_lower, "href").map(decode_entities);
                    let Some(url) = href.and_then(|href| clean_url(href.trim()).ok()) else {
                        report.skipped += 1;
                        continue;
                    };
                    if self.bookmarks.len() >= MAX_BOOKMARKS
                        || self.bookmarks.iter().any(|b| b.url == url)
                    {
                        report.skipped += 1;
                        continue;
                    }
                    // Markup im Titel (z. B. <b>) entfernen, Rest als Text behalten.
                    let mut plain = String::new();
                    let mut in_tag = false;
                    for ch in title_raw.chars() {
                        match ch {
                            '<' => in_tag = true,
                            '>' => in_tag = false,
                            _ if !in_tag => plain.push(ch),
                            _ => {}
                        }
                    }
                    let title = clean_title(&decode_entities(&plain), &url);
                    self.bookmarks.insert(
                        0,
                        Bookmark {
                            id: Uuid::new_v4().to_string(),
                            title,
                            url,
                            created_at: now,
                            folder: folders.last().cloned().flatten(),
                        },
                    );
                    report.added += 1;
                }
                _ => {}
            }
        }
        Ok(report)
    }

    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }

    pub fn bookmarks(&self) -> &[Bookmark] {
        &self.bookmarks
    }

    /// Merkt sich einen Seitenbesuch. Nicht-Webadressen werden still ignoriert.
    /// Wiederholte Besuche derselben Adresse hintereinander ergeben einen Eintrag.
    pub fn record_visit(&mut self, url: &str, title: &str, now: u64) {
        let Ok(url) = clean_url(url) else { return };
        let title = clean_title(title, &url);

        if let Some(first) = self.history.first_mut() {
            if first.url == url {
                first.title = title;
                first.visited_at = now;
                return;
            }
        }
        self.history.insert(
            0,
            HistoryEntry {
                id: Uuid::new_v4().to_string(),
                title,
                url,
                visited_at: now,
            },
        );
        self.history.truncate(MAX_HISTORY);
    }

    /// Vorschläge für die Adressleiste aus Lesezeichen und Verlauf (nur lokal).
    ///
    /// Treffer in Titel oder Adresse, ohne Groß-/Kleinschreibung. Reihenfolge: Lesezeichen vor
    /// Verlauf, Adressen die mit der Eingabe beginnen (ohne `https://`/`www.`) vor sonstigen
    /// Treffern, jeweils neueste zuerst. Doppelte Adressen erscheinen nur einmal.
    pub fn suggest(&self, query: &str, limit: usize) -> Vec<Suggestion> {
        let query = query.trim().to_lowercase();
        if query.is_empty() || limit == 0 || query.chars().count() > MAX_URL_CHARS {
            return Vec::new();
        }
        let strip = |url: &str| {
            url.trim_start_matches("https://")
                .trim_start_matches("http://")
                .trim_start_matches("www.")
                .to_lowercase()
        };

        let mut scored: Vec<(u8, Suggestion)> = Vec::new();
        let mut push = |title: &str, url: &str, bookmarked: bool| {
            if scored.iter().any(|(_, existing)| existing.url == url) {
                return;
            }
            let plain = strip(url);
            let matches_url = plain.contains(&query);
            if !matches_url && !title.to_lowercase().contains(&query) {
                return;
            }
            let rank = match (bookmarked, plain.starts_with(&query)) {
                (true, true) => 0,
                (false, true) => 1,
                (true, false) => 2,
                (false, false) => 3,
            };
            scored.push((
                rank,
                Suggestion {
                    title: title.to_string(),
                    url: url.to_string(),
                    bookmarked,
                },
            ));
        };
        for bookmark in &self.bookmarks {
            push(&bookmark.title, &bookmark.url, true);
        }
        for entry in &self.history {
            push(&entry.title, &entry.url, false);
        }
        scored.sort_by_key(|(rank, _)| *rank); // stabil: Reihenfolge „neueste zuerst“ bleibt
        scored
            .into_iter()
            .take(limit)
            .map(|(_, suggestion)| suggestion)
            .collect()
    }

    pub fn remove_history(&mut self, id: &str) -> Result<(), LibraryError> {
        let before = self.history.len();
        self.history.retain(|entry| entry.id != id);
        if self.history.len() == before {
            return Err(LibraryError::NotFound);
        }
        Ok(())
    }

    /// Entfernt Besuche vor `cutoff` (Sekunden seit 1970) und liefert deren Anzahl.
    pub fn prune_history(&mut self, cutoff: u64) -> usize {
        let before = self.history.len();
        self.history.retain(|entry| entry.visited_at >= cutoff);
        before - self.history.len()
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        clean_url(url).is_ok_and(|url| self.bookmarks.iter().any(|b| b.url == url))
    }

    /// Setzt oder entfernt ein Lesezeichen. Gibt zurück, ob die Seite danach ein Lesezeichen ist.
    pub fn toggle_bookmark(
        &mut self,
        url: &str,
        title: &str,
        now: u64,
    ) -> Result<bool, LibraryError> {
        let url = clean_url(url)?;
        if let Some(position) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(position);
            return Ok(false);
        }
        if self.bookmarks.len() >= MAX_BOOKMARKS {
            return Err(LibraryError::TooManyBookmarks);
        }
        let title = clean_title(title, &url);
        self.bookmarks.insert(
            0,
            Bookmark {
                id: Uuid::new_v4().to_string(),
                title,
                url,
                created_at: now,
                folder: None,
            },
        );
        Ok(true)
    }

    /// Legt ein Lesezeichen in einen Ordner (`None`/leer = ohne Ordner).
    pub fn set_bookmark_folder(
        &mut self,
        id: &str,
        folder: Option<&str>,
    ) -> Result<(), LibraryError> {
        let bookmark = self
            .bookmarks
            .iter_mut()
            .find(|bookmark| bookmark.id == id)
            .ok_or(LibraryError::NotFound)?;
        bookmark.folder = folder.and_then(clean_folder_path);
        Ok(())
    }

    /// Lesezeichen im gängigen Netscape-HTML-Format (von allen Browsern importierbar).
    /// Alle Texte werden maskiert; es entstehen nur http(s)-Links.
    pub fn export_html(&self) -> String {
        let mut out = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
        );
        self.export_level(None, &mut out);
        out.push_str("</DL><p>\n");
        out
    }

    /// Schreibt die Unterordner und Lesezeichen einer Ebene (`parent` = Pfad des Elternordners).
    fn export_level(&self, parent: Option<&str>, out: &mut String) {
        let mut children: Vec<&str> = self
            .bookmarks
            .iter()
            .filter_map(|b| b.folder.as_deref())
            .filter_map(|path| match parent {
                None => path.split(FOLDER_SEP).next(),
                Some(p) => path
                    .strip_prefix(p)
                    .and_then(|rest| rest.strip_prefix(FOLDER_SEP))
                    .and_then(|rest| rest.split(FOLDER_SEP).next()),
            })
            .collect();
        children.sort_unstable();
        children.dedup();
        for child in children {
            let path = match parent {
                None => child.to_string(),
                Some(p) => format!("{p}{FOLDER_SEP}{child}"),
            };
            out.push_str(&format!("<DT><H3>{}</H3>\n<DL><p>\n", escape_html(child)));
            self.export_level(Some(&path), out);
            out.push_str("</DL><p>\n");
        }
        for b in self
            .bookmarks
            .iter()
            .filter(|b| b.folder.as_deref() == parent)
        {
            out.push_str(&format!(
                "<DT><A HREF=\"{}\" ADD_DATE=\"{}\">{}</A>\n",
                escape_html(&b.url),
                b.created_at,
                escape_html(&b.title)
            ));
        }
    }

    pub fn remove_bookmark(&mut self, id: &str) -> Result<(), LibraryError> {
        let before = self.bookmarks.len();
        self.bookmarks.retain(|bookmark| bookmark.id != id);
        if self.bookmarks.len() == before {
            return Err(LibraryError::NotFound);
        }
        Ok(())
    }

    /// Schreibt atomar, nur für den Besitzer lesbar.
    pub fn save(&self, path: &Path) -> Result<(), LibraryError> {
        self.save_with_key(path, None)
    }

    /// Wie [`Library::save`]; mit Schlüssel wird die Datei verschlüsselt.
    pub fn save_with_key(
        &self,
        path: &Path,
        key: Option<&secure_store::Key>,
    ) -> Result<(), LibraryError> {
        let json = serde_json::to_string_pretty(&FileFormat {
            version: VERSION,
            library: self.clone(),
        })?;
        let bytes = match key {
            Some(key) => secure_store::seal(key, json.as_bytes())?,
            None => json.into_bytes(),
        };
        secure_store::write_atomic_private(path, &bytes)?;
        Ok(())
    }

    /// Lädt die Datei. Fehlt sie, ist die Bibliothek leer. Ungültige Einträge werden verworfen.
    pub fn load(path: &Path) -> Result<Self, LibraryError> {
        Self::load_with_key(path, None)
    }

    /// Wie [`Library::load`]; liest verschlüsselte und alte Klartextdateien.
    pub fn load_with_key(
        path: &Path,
        key: Option<&secure_store::Key>,
    ) -> Result<Self, LibraryError> {
        let metadata = match fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error.into()),
        };
        if metadata.len() > MAX_FILE_BYTES {
            return Err(LibraryError::TooLarge);
        }
        let raw = fs::read(path)?;
        let plain = match key {
            Some(key) => secure_store::open(key, &raw)?,
            None => raw,
        };
        let file: FileFormat = serde_json::from_slice(&plain)?;
        if file.version != VERSION {
            return Err(LibraryError::Version(file.version));
        }
        let mut library = file.library;
        library
            .history
            .retain(|entry| clean_url(&entry.url).is_ok());
        library
            .bookmarks
            .retain(|bookmark| clean_url(&bookmark.url).is_ok());
        for bookmark in &mut library.bookmarks {
            bookmark.folder = bookmark.folder.as_deref().and_then(clean_folder);
        }
        library.history.truncate(MAX_HISTORY);
        library.bookmarks.truncate(MAX_BOOKMARKS);
        Ok(library)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_history_removes_only_old_visits() {
        let mut library = Library::default();
        library.record_visit("https://alt.example/", "alt", 10);
        library.record_visit("https://neu.example/", "neu", 100);
        assert_eq!(library.prune_history(50), 1);
        assert_eq!(library.history().len(), 1);
        assert_eq!(library.history()[0].title, "neu");
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("andromeda-lib-{}-{name}", Uuid::new_v4()))
    }

    #[test]
    fn visits_are_recorded_newest_first_and_deduplicated() {
        let mut library = Library::default();
        library.record_visit("https://a.example/", "A", 1);
        library.record_visit("https://a.example/#top", "A neu", 2);
        library.record_visit("https://b.example/", "B", 3);

        assert_eq!(library.history().len(), 2);
        assert_eq!(library.history()[0].title, "B");
        assert_eq!(library.history()[1].title, "A neu");
        assert_eq!(library.history()[1].visited_at, 2);
    }

    #[test]
    fn non_web_urls_and_credentials_are_never_stored() {
        let mut library = Library::default();
        library.record_visit("javascript:alert(1)", "x", 1);
        library.record_visit("file:///etc/passwd", "x", 1);
        library.record_visit("andromeda://start", "x", 1);
        assert!(library.history().is_empty());

        library.record_visit("https://nutzer:geheim@a.example/pfad?x=1#frag", "", 1);
        let entry = &library.history()[0];
        assert_eq!(entry.url, "https://a.example/pfad?x=1");
        assert!(!entry.url.contains("geheim"));
        assert_eq!(entry.title, entry.url);
    }

    #[test]
    fn history_is_capped_and_titles_truncated() {
        let mut library = Library::default();
        for index in 0..(MAX_HISTORY + 50) {
            library.record_visit(
                &format!("https://site{index}.example/"),
                &"t".repeat(500),
                index as u64,
            );
        }
        assert_eq!(library.history().len(), MAX_HISTORY);
        assert_eq!(library.history()[0].title.chars().count(), MAX_TITLE_CHARS);
    }

    #[test]
    fn bookmarks_toggle_and_remove() {
        let mut library = Library::default();
        assert!(
            library
                .toggle_bookmark("https://a.example/", "A", 1)
                .unwrap()
        );
        assert!(library.is_bookmarked("https://a.example/#x"));
        assert!(
            !library
                .toggle_bookmark("https://a.example/", "A", 2)
                .unwrap()
        );
        assert!(library.bookmarks().is_empty());

        library
            .toggle_bookmark("https://b.example/", "B", 3)
            .unwrap();
        let id = library.bookmarks()[0].id.clone();
        library.remove_bookmark(&id).unwrap();
        assert!(matches!(
            library.remove_bookmark(&id),
            Err(LibraryError::NotFound)
        ));
        assert!(matches!(
            library.toggle_bookmark("ftp://x.example/", "x", 1),
            Err(LibraryError::UnsupportedUrl)
        ));
    }

    #[test]
    fn history_entries_can_be_removed_and_cleared() {
        let mut library = Library::default();
        library.record_visit("https://a.example/", "A", 1);
        library.record_visit("https://b.example/", "B", 2);
        let id = library.history()[0].id.clone();
        library.remove_history(&id).unwrap();
        assert_eq!(library.history().len(), 1);
        library.clear_history();
        assert!(library.history().is_empty());
    }

    #[test]
    fn save_and_load_roundtrip_owner_only() {
        let path = temp_path("library.json");
        let mut library = Library::default();
        library.record_visit("https://a.example/", "A", 1);
        library
            .toggle_bookmark("https://b.example/", "B", 2)
            .unwrap();
        library.save(&path).unwrap();

        assert_eq!(Library::load(&path).unwrap(), library);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let _ = fs::remove_file(path);
    }

    #[test]
    fn missing_file_is_empty_and_bad_files_are_errors() {
        assert_eq!(
            Library::load(&temp_path("fehlt.json")).unwrap(),
            Library::default()
        );

        let bad = temp_path("bad.json");
        fs::write(&bad, "{ kein json").unwrap();
        assert!(Library::load(&bad).is_err());
        fs::write(&bad, r#"{"version":99,"history":[],"bookmarks":[]}"#).unwrap();
        assert!(matches!(
            Library::load(&bad),
            Err(LibraryError::Version(99))
        ));
        let _ = fs::remove_file(bad);
    }

    #[test]
    fn loading_drops_dangerous_entries() {
        let path = temp_path("evil.json");
        fs::write(
            &path,
            r#"{"version":1,"history":[{"id":"1","title":"x","url":"javascript:alert(1)","visited_at":1},
            {"id":"2","title":"ok","url":"https://ok.example/","visited_at":2}],"bookmarks":[]}"#,
        )
        .unwrap();
        let library = Library::load(&path).unwrap();
        assert_eq!(library.history().len(), 1);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn suggestions_rank_bookmarks_and_prefixes_first_and_dedupe() {
        let mut library = Library::default();
        library.record_visit("https://www.rust-lang.org/", "Rust Programming Language", 1);
        library.record_visit("https://docs.example/rust-guide", "Anleitung", 2);
        library.record_visit("https://poki.com/", "Poki Spiele", 3);
        library
            .toggle_bookmark("https://docs.example/rust-guide", "Rust Guide", 4)
            .unwrap();

        let hits = library.suggest("rust", 10);
        assert_eq!(hits.len(), 2, "Duplikat (Lesezeichen + Verlauf) nur einmal");
        // Lesezeichen mit Treffer nur in der Adresse (nicht am Anfang) rangiert nach Präfix-Treffer im Verlauf? Nein:
        // Rang: (Lesezeichen, kein Präfix)=2 < (Verlauf, Präfix)=1 → Präfix-Verlauf zuerst.
        assert_eq!(hits[0].url, "https://www.rust-lang.org/");
        assert!(!hits[0].bookmarked);
        assert!(hits[1].bookmarked);

        assert_eq!(library.suggest("POKI", 5)[0].url, "https://poki.com/");
        assert!(library.suggest("   ", 5).is_empty());
        assert!(library.suggest("nichts-passt", 5).is_empty());
        assert_eq!(library.suggest("rust", 1).len(), 1);
    }

    #[test]
    fn folders_are_cleaned_and_exported_escaped() {
        let mut library = Library::default();
        library
            .toggle_bookmark("https://a.test/?x=1&y=2", "<b>A</b> \"q\"", 5)
            .unwrap();
        library.toggle_bookmark("https://b.test/", "B", 6).unwrap();
        let id = library.bookmarks()[1].id.clone();
        library
            .set_bookmark_folder(&id, Some("  Spiele \n <Neu>  "))
            .unwrap();
        assert_eq!(
            library.bookmarks()[1].folder.as_deref(),
            Some("Spiele <Neu>")
        );
        assert!(library.set_bookmark_folder("nope", None).is_err());

        let html = library.export_html();
        assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
        assert!(html.contains("<H3>Spiele &lt;Neu&gt;</H3>"));
        assert!(html.contains("HREF=\"https://a.test/?x=1&amp;y=2\""));
        assert!(html.contains("&lt;b&gt;A&lt;/b&gt; &quot;q&quot;"));
        assert!(!html.contains("<b>"));

        library.set_bookmark_folder(&id, Some("A/ B //C")).unwrap();
        assert_eq!(library.bookmarks()[1].folder.as_deref(), Some("A / B / C"));
        library.set_bookmark_folder(&id, Some("   ")).unwrap();
        assert_eq!(library.bookmarks()[1].folder, None);
    }

    #[test]
    fn nested_folders_survive_export_and_import() {
        let html = "<DL><p><DT><H3>Arbeit</H3><DL><p>\
            <DT><A HREF=\"https://a.test/\">A</A>\
            <DT><H3>Projekte</H3><DL><p><DT><A HREF=\"https://b.test/\">B</A></DL><p>\
            </DL><p><DT><A HREF=\"https://c.test/\">C</A></DL><p>";
        let mut first = Library::default();
        let report = first.import_html(html, 1).unwrap();
        assert_eq!(report.added, 3);
        let folder_of = |lib: &Library, url: &str| {
            lib.bookmarks()
                .iter()
                .find(|b| b.url == url)
                .and_then(|b| b.folder.clone())
        };
        assert_eq!(
            folder_of(&first, "https://a.test/").as_deref(),
            Some("Arbeit")
        );
        assert_eq!(
            folder_of(&first, "https://b.test/").as_deref(),
            Some("Arbeit / Projekte")
        );
        assert_eq!(folder_of(&first, "https://c.test/"), None);

        let exported = first.export_html();
        let mut second = Library::default();
        second.import_html(&exported, 2).unwrap();
        for url in ["https://a.test/", "https://b.test/", "https://c.test/"] {
            assert_eq!(folder_of(&first, url), folder_of(&second, url));
        }
        // Tiefer als erlaubt wird auf die letzte erlaubte Ebene gekürzt.
        let deep = "<DL><DT><H3>1</H3><DL><DT><H3>2</H3><DL><DT><H3>3</H3><DL><DT><H3>4</H3><DL>\
            <DT><H3>5</H3><DL><DT><A HREF=\"https://d.test/\">D</A></DL></DL></DL></DL></DL></DL>";
        let mut third = Library::default();
        third.import_html(deep, 3).unwrap();
        assert_eq!(
            folder_of(&third, "https://d.test/").as_deref(),
            Some("1 / 2 / 3 / 4")
        );
    }

    #[test]
    fn old_files_without_folder_still_load() {
        let dir = std::env::temp_dir().join(format!("andv-lib-old-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.json");
        fs::write(
            &path,
            r#"{"version":1,"history":[],"bookmarks":[{"id":"1","title":"x","url":"https://ok.example/","created_at":1}]}"#,
        )
        .unwrap();
        let library = Library::load(&path).unwrap();
        assert_eq!(library.bookmarks()[0].folder, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_netscape_html_safely() {
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<DL><p>
<DT><H3>Spiele &amp; Mehr</H3>
<DL><p>
<DT><A HREF="https://a.test/?x=1&amp;y=2" ADD_DATE="1">Titel &lt;1&gt; <b>fett</b></A>
<DT><H3>Innen</H3>
<DL><p><DT><a href='https://innen.test/'>Innen-Link</a></DL><p>
<DT><A HREF="javascript:alert(1)">böse</A>
<DT><A HREF="file:///etc/passwd">datei</A>
</DL><p>
<DT><A HREF="https://a.test/?x=1&amp;y=2">doppelt</A>
<DT><A HREF=https://lose.test/>ohne Quotes</A>
<DT><A>ohne href</A>
</DL><p>"#;
        let mut library = Library::default();
        let report = library.import_html(html, 9).unwrap();
        assert_eq!(
            report,
            ImportReport {
                added: 3,
                skipped: 4
            }
        );
        let by = |url: &str| {
            library
                .bookmarks()
                .iter()
                .find(|b| b.url == url)
                .unwrap()
                .clone()
        };
        let a = by("https://a.test/?x=1&y=2");
        assert_eq!(a.title, "Titel <1> fett");
        assert_eq!(a.folder.as_deref(), Some("Spiele & Mehr"));
        assert_eq!(
            by("https://innen.test/").folder.as_deref(),
            Some("Spiele & Mehr / Innen")
        );
        assert_eq!(by("https://lose.test/").folder, None);
        assert!(
            library
                .bookmarks()
                .iter()
                .all(|b| b.url.starts_with("https://"))
        );
        // Zweiter Import legt nichts doppelt an.
        assert_eq!(library.import_html(html, 9).unwrap().added, 0);
    }

    #[test]
    fn import_roundtrips_export_and_respects_limits() {
        let mut source = Library::default();
        source
            .toggle_bookmark("https://r.test/a?b=1&c=2", "A & B", 1)
            .unwrap();
        let id = source.bookmarks()[0].id.clone();
        source.set_bookmark_folder(&id, Some("Ordner")).unwrap();
        let mut target = Library::default();
        target.import_html(&source.export_html(), 2).unwrap();
        assert_eq!(target.bookmarks()[0].title, "A & B");
        assert_eq!(target.bookmarks()[0].folder.as_deref(), Some("Ordner"));
        assert_eq!(target.bookmarks()[0].url, "https://r.test/a?b=1&c=2");

        let big = "x".repeat(MAX_IMPORT_BYTES + 1);
        assert!(matches!(
            Library::default().import_html(&big, 0),
            Err(LibraryError::TooLarge)
        ));

        let many: String = (0..MAX_BOOKMARKS + 50)
            .map(|i| format!("<DT><A HREF=\"https://m.test/{i}\">m</A>\n"))
            .collect();
        let mut library = Library::default();
        let report = library.import_html(&many, 0).unwrap();
        assert_eq!(library.bookmarks().len(), MAX_BOOKMARKS);
        assert_eq!(report.skipped, 50);
        // Kaputtes HTML darf nicht abstürzen.
        let _ = Library::default().import_html("<a href=\"https://x.test/\"<<<>>></a<h3", 0);
    }
}
