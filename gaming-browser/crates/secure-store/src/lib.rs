//! Verschlüsselte lokale Dateien (ChaCha20-Poly1305).
//!
//! Dateiformat: `ANDV1` + 12 Byte Nonce + Chiffretext (inkl. 16 Byte Tag).
//! Der Schlüssel kommt von einem [`KeyProvider`]; aktuell eine Schlüsseldatei
//! (Modus 0600). Ein OS-Schlüsselbund ist als weiterer Provider vorgesehen.
#![forbid(unsafe_code)]

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key as AeadKey, Nonce};

const MAGIC: &[u8] = b"ANDV1";
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("E/A-Fehler: {0}")]
    Io(#[from] io::Error),
    #[error("Zufallszahlen nicht verfügbar")]
    Random,
    #[error("Datei ist beschädigt oder der Schlüssel passt nicht")]
    Decrypt,
    #[error("Schlüsseldatei ist ungültig")]
    BadKey,
    #[error("Schlüsselbund nicht verfügbar")]
    Keyring,
    #[error("Die Passphrase ist zu kurz (mindestens 8 Zeichen)")]
    WeakPassphrase,
}

/// 256-Bit-Schlüssel. Wird beim Löschen überschrieben und nie ausgegeben.
pub struct Key([u8; KEY_LEN]);

impl Key {
    pub fn generate() -> Result<Self, StoreError> {
        let mut bytes = [0u8; KEY_LEN];
        getrandom::fill(&mut bytes).map_err(|_| StoreError::Random)?;
        Ok(Self(bytes))
    }

    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(bytes)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(<verborgen>)")
    }
}

/// Liefert den Schlüssel (Schlüsseldatei, später OS-Schlüsselbund).
pub trait KeyProvider {
    fn key(&self) -> Result<Key, StoreError>;
}

/// Schlüssel in einer Datei (Modus 0600); wird beim ersten Start angelegt.
pub struct FileKeyProvider {
    path: PathBuf,
}

impl FileKeyProvider {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl KeyProvider for FileKeyProvider {
    fn key(&self) -> Result<Key, StoreError> {
        match fs::read(&self.path) {
            Ok(bytes) => {
                let array: [u8; KEY_LEN] = bytes.try_into().map_err(|_| StoreError::BadKey)?;
                Ok(Key::from_bytes(array))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let key = Key::generate()?;
                if let Some(parent) = self.path.parent() {
                    fs::create_dir_all(parent)?;
                }
                write_private(&self.path, &key.0)?;
                Ok(key)
            }
            Err(error) => Err(error.into()),
        }
    }
}

/// Ablage für ein einzelnes Geheimnis (OS-Schlüsselbund; in Tests ein Speicher-Fake).
pub trait SecretBackend {
    /// `Ok(None)` = noch nichts gespeichert; `Err` = Schlüsselbund nicht verfügbar.
    fn get(&self) -> Result<Option<Vec<u8>>, StoreError>;
    fn set(&self, secret: &[u8]) -> Result<(), StoreError>;
}

/// OS-Schlüsselbund (Secret Service, Windows-Anmeldeinformationsverwaltung, macOS-Schlüsselbund).
pub struct KeyringBackend {
    entry: keyring::Entry,
}

impl KeyringBackend {
    pub fn new(service: &str, user: &str) -> Result<Self, StoreError> {
        let entry = keyring::Entry::new(service, user).map_err(|_| StoreError::Keyring)?;
        Ok(Self { entry })
    }
}

impl SecretBackend for KeyringBackend {
    fn get(&self) -> Result<Option<Vec<u8>>, StoreError> {
        match self.entry.get_secret() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(StoreError::Keyring),
        }
    }

    fn set(&self, secret: &[u8]) -> Result<(), StoreError> {
        self.entry
            .set_secret(secret)
            .map_err(|_| StoreError::Keyring)
    }
}

/// Schlüssel im Schlüsselbund. Ist dort keiner, wird ein vorhandener Dateischlüssel
/// übernommen (und die Datei danach gelöscht) oder ein neuer erzeugt. Ist der
/// Schlüsselbund nicht verfügbar, nutzt der Aufrufer die Schlüsseldatei.
pub struct KeyringProvider<B: SecretBackend> {
    backend: B,
    legacy_file: Option<PathBuf>,
}

impl<B: SecretBackend> KeyringProvider<B> {
    pub fn new(backend: B, legacy_file: Option<PathBuf>) -> Self {
        Self {
            backend,
            legacy_file,
        }
    }
}

impl<B: SecretBackend> KeyProvider for KeyringProvider<B> {
    fn key(&self) -> Result<Key, StoreError> {
        if let Some(secret) = self.backend.get()? {
            let array: [u8; KEY_LEN] = secret.try_into().map_err(|_| StoreError::BadKey)?;
            return Ok(Key::from_bytes(array));
        }
        let (key, migrated) = match &self.legacy_file {
            Some(path) if path.exists() => (FileKeyProvider::new(path).key()?, true),
            _ => (Key::generate()?, false),
        };
        self.backend.set(&key.0)?;
        // Erst löschen, wenn der Schlüsselbund den Schlüssel sicher zurückgibt.
        if migrated && self.backend.get()?.as_deref() == Some(&key.0[..]) {
            if let Some(path) = &self.legacy_file {
                let _ = fs::remove_file(path);
            }
        }
        Ok(key)
    }
}

/// Bevorzugt den Schlüsselbund, sonst die Schlüsseldatei in `dir`.
pub fn default_key(dir: &Path) -> Result<Key, StoreError> {
    let file = dir.join("store.key");
    if let Ok(backend) = KeyringBackend::new("com.andromeda.browser", "store-key") {
        if let Ok(key) = KeyringProvider::new(backend, Some(file.clone())).key() {
            return Ok(key);
        }
    }
    FileKeyProvider::new(file).key()
}

const PASS_MAGIC: &[u8] = b"ANDP1";
const SALT_LEN: usize = 16;
/// Mindestlänge der Passphrase für Sync-Dateien (zeichenweise gezählt).
pub const MIN_PASSPHRASE_CHARS: usize = 8;

fn passphrase_key(passphrase: &str, salt: &[u8]) -> Result<Key, StoreError> {
    if passphrase.chars().count() < MIN_PASSPHRASE_CHARS {
        return Err(StoreError::WeakPassphrase);
    }
    let mut bytes = [0u8; KEY_LEN];
    argon2::Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut bytes)
        .map_err(|_| StoreError::BadKey)?;
    Ok(Key::from_bytes(bytes))
}

/// Verschlüsselt für den Austausch zwischen Geräten: `ANDP1` + Salz + Nonce + Chiffretext.
/// Der Schlüssel wird mit Argon2id aus der Passphrase abgeleitet und nie gespeichert.
pub fn seal_with_passphrase(passphrase: &str, plaintext: &[u8]) -> Result<Vec<u8>, StoreError> {
    let mut salt = [0u8; SALT_LEN];
    getrandom::fill(&mut salt).map_err(|_| StoreError::Random)?;
    let key = passphrase_key(passphrase, &salt)?;
    let inner = seal(&key, plaintext)?;
    let mut out = Vec::with_capacity(PASS_MAGIC.len() + SALT_LEN + inner.len());
    out.extend_from_slice(PASS_MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&inner);
    Ok(out)
}

/// Gegenstück zu [`seal_with_passphrase`]; Daten ohne Kennung werden nie durchgereicht.
pub fn open_with_passphrase(passphrase: &str, data: &[u8]) -> Result<Vec<u8>, StoreError> {
    let rest = data.strip_prefix(PASS_MAGIC).ok_or(StoreError::Decrypt)?;
    if rest.len() < SALT_LEN + MAGIC.len() {
        return Err(StoreError::Decrypt);
    }
    let (salt, inner) = rest.split_at(SALT_LEN);
    if !inner.starts_with(MAGIC) {
        return Err(StoreError::Decrypt);
    }
    let key = passphrase_key(passphrase, salt)?;
    open(&key, inner)
}

/// Bytes als Text (Base64) für Dateien, die eine Weboberfläche als Text lesen kann.
pub fn armor(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub fn unarmor(text: &str) -> Result<Vec<u8>, StoreError> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(text.trim())
        .map_err(|_| StoreError::Decrypt)
}

pub fn seal(key: &Key, plaintext: &[u8]) -> Result<Vec<u8>, StoreError> {
    let cipher = ChaCha20Poly1305::new(AeadKey::from_slice(&key.0));
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).map_err(|_| StoreError::Random)?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), plaintext)
        .map_err(|_| StoreError::Decrypt)?;
    let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Entschlüsselt. Daten ohne Kennung gelten als alte Klartextdatei und werden
/// unverändert zurückgegeben (Migration); beim nächsten Speichern werden sie verschlüsselt.
pub fn open(key: &Key, data: &[u8]) -> Result<Vec<u8>, StoreError> {
    let Some(rest) = data.strip_prefix(MAGIC) else {
        return Ok(data.to_vec());
    };
    if rest.len() < NONCE_LEN + 16 {
        return Err(StoreError::Decrypt);
    }
    let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
    let cipher = ChaCha20Poly1305::new(AeadKey::from_slice(&key.0));
    cipher
        .decrypt(Nonce::from_slice(nonce), ciphertext)
        .map_err(|_| StoreError::Decrypt)
}

/// Atomar schreiben, nur für den Besitzer lesbar.
pub fn write_atomic_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp = path.with_extension("tmp");
    write_private(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_no_plaintext() {
        let key = Key::generate().unwrap();
        let sealed = seal(&key, b"https://geheim.example/").unwrap();
        assert!(sealed.starts_with(MAGIC));
        assert!(!sealed.windows(6).any(|w| w == b"geheim"));
        assert_eq!(open(&key, &sealed).unwrap(), b"https://geheim.example/");
    }

    #[test]
    fn nonce_differs_every_time() {
        let key = Key::generate().unwrap();
        assert_ne!(seal(&key, b"x").unwrap(), seal(&key, b"x").unwrap());
    }

    #[test]
    fn wrong_key_and_tampering_fail() {
        let key = Key::generate().unwrap();
        let other = Key::generate().unwrap();
        let mut sealed = seal(&key, b"daten").unwrap();
        assert!(open(&other, &sealed).is_err());
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert!(open(&key, &sealed).is_err());
        assert!(open(&key, b"ANDV1kurz").is_err());
    }

    #[test]
    fn legacy_plaintext_passes_through() {
        let key = Key::generate().unwrap();
        assert_eq!(open(&key, b"{\"a\":1}").unwrap(), b"{\"a\":1}");
    }

    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        value: RefCell<Option<Vec<u8>>>,
        broken: bool,
    }

    impl SecretBackend for Fake {
        fn get(&self) -> Result<Option<Vec<u8>>, StoreError> {
            if self.broken {
                return Err(StoreError::Keyring);
            }
            Ok(self.value.borrow().clone())
        }
        fn set(&self, secret: &[u8]) -> Result<(), StoreError> {
            if self.broken {
                return Err(StoreError::Keyring);
            }
            *self.value.borrow_mut() = Some(secret.to_vec());
            Ok(())
        }
    }

    #[test]
    fn keyring_provider_creates_then_reuses_key() {
        let provider = KeyringProvider::new(Fake::default(), None);
        let sealed = seal(&provider.key().unwrap(), b"a").unwrap();
        assert_eq!(open(&provider.key().unwrap(), &sealed).unwrap(), b"a");
    }

    #[test]
    fn keyring_provider_migrates_and_deletes_file_key() {
        let dir = std::env::temp_dir().join(format!("andv-mig-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("store.key");
        let old = FileKeyProvider::new(&file).key().unwrap();
        let sealed = seal(&old, b"alt").unwrap();
        let provider = KeyringProvider::new(Fake::default(), Some(file.clone()));
        assert_eq!(open(&provider.key().unwrap(), &sealed).unwrap(), b"alt");
        assert!(!file.exists());
        assert_eq!(open(&provider.key().unwrap(), &sealed).unwrap(), b"alt");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_keyring_keeps_file_key() {
        let dir = std::env::temp_dir().join(format!("andv-brk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("store.key");
        FileKeyProvider::new(&file).key().unwrap();
        let broken = Fake {
            broken: true,
            ..Default::default()
        };
        assert!(
            KeyringProvider::new(broken, Some(file.clone()))
                .key()
                .is_err()
        );
        assert!(file.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_key_is_created_once_with_0600() {
        let dir = std::env::temp_dir().join(format!("andv-key-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let provider = FileKeyProvider::new(dir.join("store.key"));
        let first = seal(&provider.key().unwrap(), b"a").unwrap();
        assert_eq!(open(&provider.key().unwrap(), &first).unwrap(), b"a");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("store.key"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        fs::write(dir.join("store.key"), b"kurz").unwrap();
        assert!(matches!(provider.key(), Err(StoreError::BadKey)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn passphrase_roundtrip_and_failures() {
        let sealed = seal_with_passphrase("correct horse", b"geheim").unwrap();
        assert!(sealed.starts_with(PASS_MAGIC));
        assert!(!sealed.windows(6).any(|w| w == b"geheim"));
        assert_eq!(
            open_with_passphrase("correct horse", &sealed).unwrap(),
            b"geheim"
        );
        assert!(open_with_passphrase("wrong phrase!", &sealed).is_err());
        assert!(open_with_passphrase("correct horse", b"klartext").is_err());
        let mut broken = sealed.clone();
        *broken.last_mut().unwrap() ^= 1;
        assert!(open_with_passphrase("correct horse", &broken).is_err());
        assert_eq!(unarmor(&armor(&sealed)).unwrap(), sealed);
        assert!(unarmor("kein base64 !!").is_err());
        assert!(matches!(
            seal_with_passphrase("kurz", b"x"),
            Err(StoreError::WeakPassphrase)
        ));
    }
}
