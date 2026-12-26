//! Tastenkürzel. Sie werden nativ abgefangen, damit sie auch dann wirken, wenn eine Webseite
//! den Fokus hat – Seiten bekommen dafür keinerlei Zugriff auf den Browser.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    NewTab,
    ReopenTab,
    CloseTab,
    NextTab,
    PreviousTab,
    FocusAddress,
    Find,
    History,
    Bookmark,
    Reload,
    Back,
    Forward,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

/// `key` ist der kleingeschriebene Name der Taste (z. B. `t`, `tab`, `f5`, `left`, `+`).
pub fn from_key(ctrl: bool, shift: bool, alt: bool, key: &str) -> Option<Shortcut> {
    use Shortcut::*;
    // AltGr meldet sich als Strg+Alt und muss Zeichen tippen dürfen.
    if ctrl && alt {
        return None;
    }
    if alt {
        return match key {
            "left" => Some(Back),
            "right" => Some(Forward),
            _ => None,
        };
    }
    if !ctrl {
        return (key == "f5").then_some(Reload);
    }
    match (key, shift) {
        ("t", false) => Some(NewTab),
        ("t", true) => Some(ReopenTab),
        ("w" | "f4", false) => Some(CloseTab),
        ("tab", false) => Some(NextTab),
        ("tab", true) => Some(PreviousTab),
        ("l", false) => Some(FocusAddress),
        ("f", false) => Some(Find),
        ("h", false) => Some(History),
        ("d", false) => Some(Bookmark),
        ("r" | "f5", _) => Some(Reload),
        ("+" | "=", _) => Some(ZoomIn),
        ("-", _) => Some(ZoomOut),
        ("0", _) => Some(ZoomReset),
        _ => None,
    }
}

/// Nächster Zoomfaktor in festen Stufen (50 % bis 300 %).
pub fn zoom_step(current: f64, shortcut: Shortcut) -> f64 {
    const STEPS: [f64; 11] = [0.5, 0.67, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 3.0];
    match shortcut {
        Shortcut::ZoomIn => STEPS
            .iter()
            .copied()
            .find(|step| *step > current + 0.001)
            .unwrap_or(3.0),
        Shortcut::ZoomOut => STEPS
            .iter()
            .rev()
            .copied()
            .find(|step| *step < current - 0.001)
            .unwrap_or(0.5),
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_actions_and_altgr_is_ignored() {
        assert_eq!(from_key(true, false, false, "t"), Some(Shortcut::NewTab));
        assert_eq!(from_key(true, true, false, "t"), Some(Shortcut::ReopenTab));
        assert_eq!(from_key(false, false, false, "f5"), Some(Shortcut::Reload));
        assert_eq!(from_key(false, false, true, "left"), Some(Shortcut::Back));
        assert_eq!(from_key(true, false, true, "+"), None);
        assert_eq!(from_key(false, false, false, "t"), None);
    }

    #[test]
    fn zoom_moves_in_steps_and_stays_in_range() {
        assert_eq!(zoom_step(1.0, Shortcut::ZoomIn), 1.1);
        assert_eq!(zoom_step(1.0, Shortcut::ZoomOut), 0.9);
        assert_eq!(zoom_step(3.0, Shortcut::ZoomIn), 3.0);
        assert_eq!(zoom_step(0.5, Shortcut::ZoomOut), 0.5);
        assert_eq!(zoom_step(2.0, Shortcut::ZoomReset), 1.0);
    }
}
