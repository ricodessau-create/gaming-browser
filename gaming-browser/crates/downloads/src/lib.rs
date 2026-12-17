#![forbid(unsafe_code)]
//! Sichere Regeln für Downloads: Dateinamen bereinigen, Risiko einstufen, nie überschreiben.
//!
//! Die Crate fasst selbst keine Dateien an außer zur Prüfung, ob ein Name frei ist.

use std::path::{Path, PathBuf};

use url::Url;

pub const MAX_FILE_NAME_CHARS: usize = 120;

/// Endungen, die beim Öffnen Code ausführen können. Solche Dateien werden markiert; der Browser
/// öffnet Downloads nie automatisch.
const DANGEROUS_EXTENSIONS: &[&str] = &[
    "exe", "msi", "bat", "cmd", "com", "scr", "pif", "ps1", "psm1", "vbs", "vbe", "js", "jse",
    "wsf", "wsh", "hta", "jar", "dll", "sys", "lnk", "reg", "cpl", "msc", "sh", "bash", "run",
    "bin", "appimage", "apk", "app", "dmg", "pkg", "deb", "rpm", "command", "workflow", "docm",
    "xlsm", "pptm", "iso", "img",
];

/// Nur Webadressen dürfen heruntergeladen werden (kein `file:`, `javascript:` usw.).
pub fn is_allowed_source(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.host_str().is_some()
}

/// Macht aus einem von der Webseite vorgeschlagenen Namen einen harmlosen Dateinamen:
/// nur der letzte Pfadteil, keine Steuer-/Sonderzeichen, keine führenden Punkte, begrenzte Länge.
pub fn sanitize_file_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\u{202e}') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned
        .trim()
        .trim_start_matches('.')
        .trim_end_matches(['.', ' ']);

    let name: String = cleaned.chars().take(MAX_FILE_NAME_CHARS).collect();
    if name.is_empty() || is_reserved_windows_name(&name) {
        return "download".to_string();
    }
    name
}

fn is_reserved_windows_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

/// Ob die Endung (auch bei Doppelendungen wie `foto.jpg.exe`) auf ausführbaren Inhalt deutet.
pub fn is_dangerous(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower
        .rsplit('.')
        .next()
        .is_some_and(|ext| lower.contains('.') && DANGEROUS_EXTENSIONS.contains(&ext))
}

/// Liefert einen freien Pfad `dir/name`, bei Bedarf `name (1).ext`, `name (2).ext` … – es wird nie
/// etwas überschrieben.
pub fn unique_path(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "download".into());
    let ext = path.extension().map(|e| e.to_string_lossy().into_owned());
    for index in 1..10_000 {
        let name = match &ext {
            Some(ext) => format!("{stem} ({index}).{ext}"),
            None => format!("{stem} ({index})"),
        };
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-{}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_sources_are_allowed() {
        assert!(is_allowed_source(
            &Url::parse("https://a.example/x.zip").unwrap()
        ));
        assert!(is_allowed_source(
            &Url::parse("http://a.example/x").unwrap()
        ));
        assert!(!is_allowed_source(
            &Url::parse("file:///etc/passwd").unwrap()
        ));
        assert!(!is_allowed_source(
            &Url::parse("javascript:alert(1)").unwrap()
        ));
        assert!(!is_allowed_source(
            &Url::parse("data:text/plain,hi").unwrap()
        ));
    }

    #[test]
    fn file_names_are_sanitized() {
        assert_eq!(sanitize_file_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_file_name("C:\\Windows\\evil.exe"), "evil.exe");
        assert_eq!(sanitize_file_name("..hidden"), "hidden");
        assert_eq!(sanitize_file_name("a<b>c:d|e?.txt"), "a_b_c_d_e_.txt");
        assert_eq!(
            sanitize_file_name("bericht.pdf.\u{202e}exe"),
            "bericht.pdf._exe"
        );
        assert_eq!(sanitize_file_name("  "), "download");
        assert_eq!(sanitize_file_name(""), "download");
        assert_eq!(sanitize_file_name("CON.txt"), "download");
        assert_eq!(sanitize_file_name("com1"), "download");
        assert_eq!(sanitize_file_name("zeile\nzwei.txt"), "zeile_zwei.txt");
        assert_eq!(
            sanitize_file_name(&"x".repeat(500)).chars().count(),
            MAX_FILE_NAME_CHARS
        );
    }

    #[test]
    fn dangerous_types_are_flagged_including_double_extensions() {
        assert!(is_dangerous("setup.exe"));
        assert!(is_dangerous("Foto.JPG.exe"));
        assert!(is_dangerous("start.sh"));
        assert!(is_dangerous("tabelle.xlsm"));
        assert!(!is_dangerous("bild.png"));
        assert!(!is_dangerous("notizen.txt"));
        assert!(!is_dangerous("exe"));
        assert!(!is_dangerous("readme"));
    }

    #[test]
    fn existing_files_are_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("andromeda-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique_path(&dir, "a.txt"), dir.join("a.txt"));

        std::fs::write(dir.join("a.txt"), "1").unwrap();
        assert_eq!(unique_path(&dir, "a.txt"), dir.join("a (1).txt"));
        std::fs::write(dir.join("a (1).txt"), "2").unwrap();
        assert_eq!(unique_path(&dir, "a.txt"), dir.join("a (2).txt"));

        std::fs::write(dir.join("ohne"), "3").unwrap();
        assert_eq!(unique_path(&dir, "ohne"), dir.join("ohne (1)"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sanitizing_keeps_unique_suffix_names() {
        assert_eq!(sanitize_file_name("evil (1).exe"), "evil (1).exe");
    }
}
