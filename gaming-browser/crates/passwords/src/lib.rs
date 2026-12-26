#![forbid(unsafe_code)]
//! Passwörter: verschlüsselt auf der Platte, streng an die Herkunft (Schema, Host, Port)
//! gebunden. Ohne Schlüssel gibt es keinen Tresor – nie wird Klartext geschrieben.

use std::path::PathBuf;

use secure_store::Key;
use serde::{Deserialize, Serialize};
use url::Url;

const MAX_ENTRIES: usize = 2_000;
const MAX_FIELD: usize = 512;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum VaultError {
    #[error("Adresse ungültig (nur https-Seiten)")]
    Site,
    #[error("Benutzername oder Passwort fehlt oder ist zu lang")]
    Field,
    #[error("Zu viele Einträge")]
    Full,
    #[error("Passwörter konnten nicht gespeichert werden")]
    Write,
    #[error("Passwortdatei ist nicht lesbar; sie wird nicht überschrieben")]
    Unreadable,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub origin: String,
    pub username: String,
    pub password: String,
}

// Kein `derive(Debug)`: Passwörter dürfen nie in Protokollen landen.
impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entry({} @ {})", self.username, self.origin)
    }
}

/// Macht aus `example.com` oder einer ganzen Adresse die Herkunft `https://example.com`.
/// Unverschlüsseltes HTTP ist nur für den eigenen Rechner erlaubt.
pub fn normalize_origin(input: &str) -> Option<String> {
    let input = input.trim();
    let url = if input.contains("://") {
        Url::parse(input).ok()?
    } else {
        Url::parse(&format!("https://{input}")).ok()?
    };
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    let secure = url.scheme() == "https" || (url.scheme() == "http" && local);
    (secure && url.host_str().is_some_and(|host| !host.is_empty()))
        .then(|| url.origin().ascii_serialization())
}

/// Zufälliges Passwort ohne leicht verwechselbare Zeichen.
pub fn generate(length: usize) -> Option<String> {
    const ALPHABET: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!#%+-=?_";
    // Werte oberhalb der größten vollen Vielfachen verwerfen, sonst wäre die Wahl schief.
    let limit = 256 - 256 % ALPHABET.len();
    let mut out = String::with_capacity(length);
    let mut buffer = [0u8; 64];
    while out.len() < length {
        getrandom::fill(&mut buffer).ok()?;
        for byte in buffer {
            if usize::from(byte) < limit && out.len() < length {
                out.push(char::from(ALPHABET[usize::from(byte) % ALPHABET.len()]));
            }
        }
    }
    Some(out)
}

pub struct Vault {
    path: PathBuf,
    entries: Vec<Entry>,
    next_id: u64,
    /// Vorhandene Datei ließ sich nicht entschlüsseln: nie überschreiben.
    unreadable: bool,
}

impl Vault {
    pub fn open(path: PathBuf, key: &Key) -> Self {
        let (entries, unreadable) = match std::fs::read(&path) {
            Ok(bytes) => match secure_store::open(key, &bytes)
                .ok()
                .and_then(|plain| serde_json::from_slice::<Vec<Entry>>(&plain).ok())
            {
                Some(entries) => (entries, false),
                None => (Vec::new(), true),
            },
            Err(error) => (Vec::new(), error.kind() != std::io::ErrorKind::NotFound),
        };
        let next_id = entries
            .iter()
            .filter_map(|entry| entry.id.strip_prefix("pw-")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        Self {
            path,
            entries,
            next_id,
            unreadable,
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn unreadable(&self) -> bool {
        self.unreadable
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// Legt einen Eintrag an oder ersetzt das Passwort desselben Benutzers derselben Seite.
    pub fn save(
        &mut self,
        key: &Key,
        site: &str,
        username: &str,
        password: &str,
    ) -> Result<(), VaultError> {
        if self.unreadable {
            return Err(VaultError::Unreadable);
        }
        let origin = normalize_origin(site).ok_or(VaultError::Site)?;
        let username = username.trim();
        if password.is_empty() || password.len() > MAX_FIELD || username.len() > MAX_FIELD {
            return Err(VaultError::Field);
        }
        let mut entries = self.entries.clone();
        match entries
            .iter_mut()
            .find(|entry| entry.origin == origin && entry.username == username)
        {
            Some(entry) => entry.password = password.to_string(),
            None => {
                if entries.len() >= MAX_ENTRIES {
                    return Err(VaultError::Full);
                }
                entries.push(Entry {
                    id: format!("pw-{}", self.next_id),
                    origin,
                    username: username.to_string(),
                    password: password.to_string(),
                });
                self.next_id += 1;
            }
        }
        self.store(key, entries)
    }

    pub fn remove(&mut self, key: &Key, id: &str) -> Result<(), VaultError> {
        if self.unreadable {
            return Err(VaultError::Unreadable);
        }
        let entries = self
            .entries
            .iter()
            .filter(|entry| entry.id != id)
            .cloned()
            .collect();
        self.store(key, entries)
    }

    /// Erst schreiben, dann übernehmen: Ein Fehler lässt den alten Stand stehen.
    fn store(&mut self, key: &Key, entries: Vec<Entry>) -> Result<(), VaultError> {
        let plain = serde_json::to_vec(&entries).map_err(|_| VaultError::Write)?;
        let sealed = secure_store::seal(key, &plain).map_err(|_| VaultError::Write)?;
        secure_store::write_atomic_private(&self.path, &sealed).map_err(|_| VaultError::Write)?;
        self.entries = entries;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("andv-pw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn origins_are_strict() {
        assert_eq!(
            normalize_origin("Example.com/login").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            normalize_origin("http://127.0.0.1:8099/x").as_deref(),
            Some("http://127.0.0.1:8099")
        );
        assert_eq!(normalize_origin("http://example.com"), None);
        assert_eq!(normalize_origin("file:///etc/passwd"), None);
        assert_eq!(normalize_origin(""), None);
    }

    #[test]
    fn entries_are_encrypted_replaced_and_reloaded() {
        let file = path("roundtrip");
        let key = Key::generate().unwrap();
        let mut vault = Vault::open(file.clone(), &key);
        vault.save(&key, "example.com", "rico", "erstes").unwrap();
        vault
            .save(&key, "https://example.com", "rico", "geheim-zwei")
            .unwrap();
        assert_eq!(vault.entries().len(), 1);
        let raw = std::fs::read(&file).unwrap();
        for secret in [&b"geheim-zwei"[..], b"rico", b"example"] {
            assert!(!raw.windows(secret.len()).any(|w| w == secret));
        }
        let mut again = Vault::open(file.clone(), &key);
        assert_eq!(again.entries()[0].password, "geheim-zwei");
        assert!(!format!("{:?}", again.entries()).contains("geheim"));
        let id = again.entries()[0].id.clone();
        again.remove(&key, &id).unwrap();
        assert!(again.entries().is_empty());
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_file_that_cannot_be_decrypted_is_never_overwritten() {
        let file = path("foreign");
        let key = Key::generate().unwrap();
        Vault::open(file.clone(), &key)
            .save(&key, "a.example", "u", "p")
            .unwrap();
        let before = std::fs::read(&file).unwrap();
        let other = Key::generate().unwrap();
        let mut vault = Vault::open(file.clone(), &other);
        assert!(vault.unreadable());
        assert_eq!(
            vault.save(&other, "b.example", "u", "p"),
            Err(VaultError::Unreadable)
        );
        assert_eq!(std::fs::read(&file).unwrap(), before);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn generated_passwords_have_the_requested_length_and_differ() {
        let first = generate(20).unwrap();
        assert_eq!(first.len(), 20);
        assert_ne!(first, generate(20).unwrap());
    }
}
