//! Bremst Seiten, die ihren Titel ständig ändern: Jeder neue Titel geht durch den Kern und
//! auf die Festplatte. Der erste erscheint sofort, danach höchstens einer je Sekunde.

use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// Titel sofort übernehmen.
    Now(String),
    /// Nach dieser Zeit den dann neuesten Titel mit [`Titles::take`] holen.
    After(Duration),
    /// Ist vorgemerkt; ein früherer Aufruf holt ihn ab.
    Waiting,
}

#[derive(Default)]
pub struct Titles {
    last: HashMap<String, Instant>,
    pending: HashMap<String, String>,
}

impl Titles {
    pub fn changed(&mut self, tab: &str, title: String, now: Instant) -> Next {
        if let Some(pending) = self.pending.get_mut(tab) {
            *pending = title;
            return Next::Waiting;
        }
        match self.last.get(tab).map(|last| now.duration_since(*last)) {
            Some(passed) if passed < PAUSE => {
                self.pending.insert(tab.to_string(), title);
                Next::After(PAUSE - passed)
            }
            _ => {
                self.last.insert(tab.to_string(), now);
                Next::Now(title)
            }
        }
    }

    pub fn take(&mut self, tab: &str, now: Instant) -> Option<String> {
        let title = self.pending.remove(tab)?;
        self.last.insert(tab.to_string(), now);
        Some(title)
    }

    /// Neue Seite oder geschlossener Tab: Titel der alten Seite verwerfen.
    pub fn forget(&mut self, tab: &str) {
        self.last.remove(tab);
        self.pending.remove(tab);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_first_title_at_once_and_then_only_the_newest_per_second() {
        let mut titles = Titles::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut change = |title: &str, ms| titles.changed("a", title.into(), at(ms));
        assert_eq!(change("eins", 0), Next::Now("eins".into()));
        assert_eq!(change("zwei", 400), Next::After(Duration::from_millis(600)));
        assert_eq!(change("drei", 500), Next::Waiting);
        assert_eq!(titles.take("a", at(1000)), Some("drei".into()));
        assert_eq!(titles.take("a", at(1000)), None);
        assert!(matches!(
            titles.changed("a", "vier".into(), at(1100)),
            Next::After(_)
        ));
        titles.forget("a");
        assert_eq!(titles.take("a", at(2100)), None);
        assert_eq!(
            titles.changed("a", "neue Seite".into(), at(1200)),
            Next::Now("neue Seite".into())
        );
    }
}
