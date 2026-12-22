#![forbid(unsafe_code)]
//! Netzwerk-Logik von Andromeda:
//! - Adressleisten-Eingabe → Navigation oder Suche
//! - Tracking-Parameter entfernen (Firefox/Brave)
//! - HTTPS-Upgrade
//! - Shields: Werbe- und Tracker-Blocker mit Filterlisten (Brave)

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use url::Url;

mod privacy;
pub use privacy::{PrivacyPolicy, PrivacySettings, SitePrivacyOverrides};

pub const INTERNAL_SCHEME: &str = "andromeda";

// ---------------------------------------------------------------------------
// Adressleiste
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SearchEngine {
    #[default]
    DuckDuckGo,
    Brave,
    Google,
    Bing,
}

impl SearchEngine {
    pub fn search_url(self, query: &str) -> Url {
        let base = match self {
            SearchEngine::DuckDuckGo => "https://duckduckgo.com/",
            SearchEngine::Brave => "https://search.brave.com/search",
            SearchEngine::Google => "https://www.google.com/search",
            SearchEngine::Bing => "https://www.bing.com/search",
        };

        let mut url = Url::parse(base).expect("statische Basis-URL ist gültig");
        url.query_pairs_mut().append_pair("q", query.trim());
        url
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavTarget {
    /// Interne Seite, z. B. `andromeda://start`.
    Internal(String),
    /// Normale Webadresse.
    Web(Url),
    /// Suchanfrage, bereits in eine Such-URL aufgelöst.
    Search(Url),
}

impl NavTarget {
    pub fn as_string(&self) -> String {
        match self {
            NavTarget::Internal(value) => value.clone(),
            NavTarget::Web(url) | NavTarget::Search(url) => url.to_string(),
        }
    }
}

/// Wandelt die Eingabe der Adressleiste in ein Navigationsziel um.
pub fn resolve_input(input: &str, engine: SearchEngine) -> NavTarget {
    let trimmed = input.trim();

    if trimmed.is_empty() {
        return NavTarget::Internal(format!("{INTERNAL_SCHEME}://start"));
    }

    if let Some(rest) = trimmed.strip_prefix(&format!("{INTERNAL_SCHEME}://")) {
        return NavTarget::Internal(format!("{INTERNAL_SCHEME}://{rest}"));
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        if let Ok(url) = Url::parse(trimmed) {
            if url.host_str().is_some() {
                return NavTarget::Web(url);
            }
        }
        return NavTarget::Search(engine.search_url(trimmed));
    }

    if !trimmed.contains(char::is_whitespace) && looks_like_host(trimmed) {
        let scheme = if is_local_host(host_part(trimmed)) {
            "http"
        } else {
            "https"
        };
        if let Ok(url) = Url::parse(&format!("{scheme}://{trimmed}")) {
            return NavTarget::Web(url);
        }
    }

    NavTarget::Search(engine.search_url(trimmed))
}

fn host_part(input: &str) -> &str {
    let end = input.find(['/', '?', '#']).unwrap_or(input.len());
    let authority = &input[..end];
    match authority.rfind(':') {
        Some(index) if authority[index + 1..].chars().all(|c| c.is_ascii_digit()) => {
            &authority[..index]
        }
        _ => authority,
    }
}

fn looks_like_host(input: &str) -> bool {
    let host = host_part(input);

    if host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }

    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 || labels.iter().any(|label| label.is_empty()) {
        return false;
    }

    let valid_label = |label: &&str| {
        label.chars().all(|c| c.is_alphanumeric() || c == '-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };

    let tld = labels[labels.len() - 1];
    labels.iter().all(valid_label) && tld.len() >= 2 && tld.chars().all(char::is_alphabetic)
}

fn is_local_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::Ipv4Addr>().is_ok()
        || host.ends_with(".local")
}

// ---------------------------------------------------------------------------
// URL-Bereinigung
// ---------------------------------------------------------------------------

const TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gclid", "gclsrc", "dclid", "msclkid", "yclid", "igshid", "mc_eid", "mc_cid",
    "_hsenc", "_hsmi", "mkt_tok", "ref_src", "twclid",
];

fn is_tracking_param(name: &str) -> bool {
    name.starts_with("utm_") || TRACKING_PARAMS.contains(&name)
}

/// Entfernt bekannte Tracking-Parameter aus der URL.
pub fn strip_tracking_params(url: &Url) -> Url {
    if !url.query_pairs().any(|(name, _)| is_tracking_param(&name)) {
        return url.clone();
    }

    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(name, _)| !is_tracking_param(name))
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();

    let mut cleaned = url.clone();
    if kept.is_empty() {
        cleaned.set_query(None);
    } else {
        cleaned.query_pairs_mut().clear().extend_pairs(kept);
    }
    cleaned
}

/// Hebt `http://` auf `https://` an, außer für lokale Adressen.
pub fn upgrade_to_https(url: &Url) -> Url {
    if url.scheme() != "http" {
        return url.clone();
    }

    match url.host_str() {
        Some(host) if !is_local_host(host) => {
            let mut upgraded = url.clone();
            if upgraded.set_scheme("https").is_ok() {
                upgraded
            } else {
                url.clone()
            }
        }
        _ => url.clone(),
    }
}

// ---------------------------------------------------------------------------
// Shields (Werbe-/Tracker-Blocker)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ShieldsLevel {
    Off,
    #[default]
    Standard,
    /// Zusätzlich: Skripte und Frames von Drittanbietern blockieren.
    Strict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResourceType {
    Document,
    Script,
    Image,
    Stylesheet,
    Subdocument,
    Xhr,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BlockReason {
    /// Host steht in einer Filterliste.
    Listed,
    /// Strikter Modus: Drittanbieter-Skript oder -Frame.
    ThirdParty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Block(BlockReason),
}

/// Plattformneutrale Shields-Regeln für native Request-Interceptor.
/// Enthält absichtlich keine WebKit-RegEx- oder JSON-spezifischen Strukturen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeShieldRules {
    /// Blockierte Hosts; Subdomains werden vom Adapter ebenfalls erfasst.
    pub blocked_hosts: Vec<String>,
    /// Ressourcentypen, auf die die Host-Blockliste angewendet wird.
    pub blocked_resource_types: Vec<ResourceType>,
    /// Drittanbieter-Skripte/-Frames zusätzlich blockieren.
    /// Nur aktivieren, wenn die Plattform den tatsächlichen Frame-Origin kennt.
    pub strict_third_party: bool,
}

impl NativeShieldRules {
    /// Prüft die Host-Blockliste für eine konkrete Unterressource.
    /// Die Third-Party-Regel bleibt absichtlich separat, da sie einen verlässlichen
    /// Initiator-Origin benötigt und nicht aus der Top-Level-URL geraten werden darf.
    pub fn blocks_request(&self, request_url: &Url, resource: ResourceType) -> bool {
        if !matches!(request_url.scheme(), "http" | "https")
            || !self.blocked_resource_types.contains(&resource)
        {
            return false;
        }

        // DNS-Hostnamen sind ohne Beachtung der Groß-/Kleinschreibung zu
        // vergleichen. Ein abschließender Punkt bezeichnet denselben DNS-Namen
        // und darf die Blockliste daher nicht umgehen.
        let Some(host) = request_url
            .host_str()
            .map(|value| value.trim_end_matches('.').to_ascii_lowercase())
        else {
            return false;
        };

        self.blocked_hosts.iter().any(|blocked| {
            let blocked = blocked.trim_end_matches('.').to_ascii_lowercase();
            !blocked.is_empty()
                && (host == blocked
                    || host
                        .strip_suffix(&blocked)
                        .is_some_and(|prefix| prefix.ends_with('.')))
        })
    }
}

/// Standard-Filter: bekannte Werbe- und Tracking-Dienste.
const BUILT_IN_BLOCKLIST: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "adservice.google.com",
    "connect.facebook.net",
    "scorecardresearch.com",
    "hotjar.com",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "adnxs.com",
    "amazon-adsystem.com",
    "quantserve.com",
    "moatads.com",
    "mixpanel.com",
];

#[derive(Debug, Clone)]
pub struct ContentBlocker {
    level: ShieldsLevel,
    blocked_hosts: HashSet<String>,
    /// Seiten, auf denen Shields ausgeschaltet sind.
    disabled_sites: HashSet<String>,
    blocked_count: u64,
}

impl Default for ContentBlocker {
    fn default() -> Self {
        Self {
            level: ShieldsLevel::default(),
            blocked_hosts: BUILT_IN_BLOCKLIST
                .iter()
                .map(|host| host.to_string())
                .collect(),
            disabled_sites: HashSet::new(),
            blocked_count: 0,
        }
    }
}

impl ContentBlocker {
    pub fn level(&self) -> ShieldsLevel {
        self.level
    }

    pub fn set_level(&mut self, level: ShieldsLevel) {
        self.level = level;
    }

    pub fn blocked_count(&self) -> u64 {
        self.blocked_count
    }

    pub fn rule_count(&self) -> usize {
        self.blocked_hosts.len()
    }

    /// Schaltet Shields für eine Seite (registrierbare Domain) an oder aus.
    pub fn set_site_enabled(&mut self, host: &str, enabled: bool) {
        let site = registrable_domain(&host.to_ascii_lowercase());
        if enabled {
            self.disabled_sites.remove(&site);
        } else {
            self.disabled_sites.insert(site);
        }
    }

    pub fn is_site_enabled(&self, host: &str) -> bool {
        !self
            .disabled_sites
            .contains(&registrable_domain(&host.to_ascii_lowercase()))
    }

    /// Liest eine Filterliste (Hosts-Format, `||domain^` oder einfache Domains).
    /// Gibt die Anzahl neu aufgenommener Regeln zurück.
    pub fn load_filter_list(&mut self, text: &str) -> usize {
        let mut added = 0;

        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(['!', '#', '[']) {
                continue;
            }

            if let Some(domain) = parse_filter_line(line) {
                if self.blocked_hosts.insert(domain) {
                    added += 1;
                }
            }
        }

        added
    }

    /// Bewertet eine Anfrage, ohne den Zähler zu verändern.
    pub fn evaluate(&self, request_url: &Url, source_url: &Url, resource: ResourceType) -> Verdict {
        if self.level == ShieldsLevel::Off || resource == ResourceType::Document {
            return Verdict::Allow;
        }

        let Some(request_host) = request_url.host_str().map(str::to_ascii_lowercase) else {
            return Verdict::Allow;
        };

        if let Some(source_host) = source_url.host_str() {
            if !self.is_site_enabled(source_host) {
                return Verdict::Allow;
            }
        }

        if self.host_is_listed(&request_host) {
            return Verdict::Block(BlockReason::Listed);
        }

        if self.level == ShieldsLevel::Strict
            && matches!(resource, ResourceType::Script | ResourceType::Subdocument)
        {
            if let Some(source_host) = source_url.host_str() {
                if registrable_domain(&request_host)
                    != registrable_domain(&source_host.to_ascii_lowercase())
                {
                    return Verdict::Block(BlockReason::ThirdParty);
                }
            }
        }

        Verdict::Allow
    }

    /// Wie [`evaluate`](Self::evaluate), zählt aber blockierte Anfragen mit.
    pub fn check(
        &mut self,
        request_url: &Url,
        source_url: &Url,
        resource: ResourceType,
    ) -> Verdict {
        let verdict = self.evaluate(request_url, source_url, resource);
        if matches!(verdict, Verdict::Block(_)) {
            self.blocked_count += 1;
        }
        verdict
    }

    /// Erzeugt ein plattformneutrales Regelpaket für native Request-Interceptor.
    /// `None`, wenn Shields aus oder für diese Seite ausgeschaltet sind.
    pub fn native_rules(&self, first_party_host: Option<&str>) -> Option<NativeShieldRules> {
        if self.level == ShieldsLevel::Off {
            return None;
        }
        if let Some(host) = first_party_host {
            if !self.is_site_enabled(host) {
                return None;
            }
        }

        let mut blocked_hosts: Vec<String> = self.blocked_hosts.iter().cloned().collect();
        blocked_hosts.sort();

        Some(NativeShieldRules {
            blocked_hosts,
            blocked_resource_types: vec![
                ResourceType::Script,
                ResourceType::Image,
                ResourceType::Stylesheet,
                ResourceType::Subdocument,
                ResourceType::Xhr,
                ResourceType::Other,
            ],
            strict_third_party: self.level == ShieldsLevel::Strict,
        })
    }

    /// Regeln im Format der WebKit-Content-Blocker (`WebKitUserContentFilter`) für Unterressourcen
    /// einer Seite von `first_party_host`. `None`, wenn nichts blockiert werden soll
    /// (Shields aus oder für diese Seite ausgeschaltet).
    ///
    /// Top-Level-Dokumente werden nie blockiert (das regelt die Navigationsrichtlinie).
    /// Im strikten Modus kommen Drittanbieter-Skripte und -Frames dazu (WebKit
    /// bestimmt „Drittanbieter“ selbst, etwas strenger als [`registrable_domain`]).
    pub fn webkit_rules(&self, first_party_host: Option<&str>) -> Option<String> {
        if self.level == ShieldsLevel::Off {
            return None;
        }
        if let Some(host) = first_party_host {
            if !self.is_site_enabled(host) {
                return None;
            }
        }

        let mut hosts: Vec<&String> = self.blocked_hosts.iter().collect();
        hosts.sort();

        let mut rules: Vec<serde_json::Value> = hosts
            .into_iter()
            .map(|host| {
                serde_json::json!({
                    "trigger": {
                        "url-filter": format!(
                            "^[a-z]+://([^/:?#]*\\.)?{}[:/?#]",
                            host.replace('.', "\\.")
                        ),
                        "resource-type": [
                            "image", "style-sheet", "script", "font", "raw",
                            "svg-document", "media", "popup", "ping", "fetch"
                        ],
                    },
                    "action": { "type": "block" },
                })
            })
            .collect();

        if self.level == ShieldsLevel::Strict {
            rules.push(serde_json::json!({
                "trigger": {
                    "url-filter": ".*",
                    "resource-type": ["script", "document"],
                    "load-type": ["third-party"],
                },
                "action": { "type": "block" },
            }));
        }

        if rules.is_empty() {
            return None;
        }
        serde_json::to_string(&rules).ok()
    }

    fn host_is_listed(&self, host: &str) -> bool {
        let mut candidate = host;

        loop {
            if self.blocked_hosts.contains(candidate) {
                return true;
            }
            match candidate.split_once('.') {
                Some((_, rest)) if rest.contains('.') => candidate = rest,
                _ => return false,
            }
        }
    }
}

fn parse_filter_line(line: &str) -> Option<String> {
    let candidate = if let Some(rest) = line.strip_prefix("||") {
        rest.split(['^', '/', '$']).next().unwrap_or("")
    } else {
        let mut parts = line.split_whitespace();
        let first = parts.next()?;
        if first == "0.0.0.0" || first == "127.0.0.1" {
            parts.next()?
        } else {
            first
        }
    };

    let domain = candidate.trim().trim_end_matches('.').to_ascii_lowercase();

    let valid = domain.contains('.')
        && domain != "localhost"
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');

    valid.then_some(domain)
}

/// Näherung der registrierbaren Domain ohne Public-Suffix-Liste:
/// letzte zwei Labels, bei `co.uk`-ähnlichen Endungen die letzten drei.
pub fn registrable_domain(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').collect();
    let count = labels.len();

    if count <= 2 {
        return host.to_string();
    }

    let tld = labels[count - 1];
    let second = labels[count - 2];
    let second_level_marker = matches!(second, "co" | "com" | "org" | "net" | "gov" | "ac" | "edu");

    let take = if tld.len() == 2 && second_level_marker {
        3
    } else {
        2
    };
    labels[count - take..].join(".")
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_rules_match_exact_hosts_subdomains_and_resource_types() {
        let blocker = ContentBlocker::default();
        let rules = blocker.native_rules(None).unwrap();

        assert!(rules.blocks_request(
            &url("https://ads.doubleclick.net/banner.js"),
            ResourceType::Script
        ));
        assert!(rules.blocks_request(
            &url("https://doubleclick.net/pixel"),
            ResourceType::Image
        ));
        assert!(!rules.blocks_request(
            &url("https://notdoubleclick.net/pixel"),
            ResourceType::Image
        ));
        assert!(!rules.blocks_request(
            &url("https://doubleclick.net/"),
            ResourceType::Document
        ));
        assert!(!rules.blocks_request(
            &url("file:///doubleclick.net/pixel"),
            ResourceType::Image
        ));
    }

    #[test]
    fn native_rules_cannot_be_bypassed_with_case_or_trailing_dns_dot() {
        let rules = NativeShieldRules {
            blocked_hosts: vec!["Ads.Example.".to_string()],
            blocked_resource_types: vec![ResourceType::Script],
            strict_third_party: false,
        };

        assert!(rules.blocks_request(
            &url("https://ads.example/banner.js"),
            ResourceType::Script
        ));
        assert!(rules.blocks_request(
            &url("https://CDN.ADS.EXAMPLE./banner.js"),
            ResourceType::Script
        ));
        assert!(!rules.blocks_request(
            &url("https://notads.example/banner.js"),
            ResourceType::Script
        ));
    }

    #[test]
    fn native_rules_are_typed_sorted_and_respect_site_policy() {
        let mut blocker = ContentBlocker::default();
        let rules = blocker.native_rules(Some("poki.com")).unwrap();
        assert!(rules.blocked_hosts.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(rules.blocked_hosts.contains(&"doubleclick.net".to_string()));
        assert!(rules.blocked_resource_types.contains(&ResourceType::Script));
        assert!(!rules.blocked_resource_types.contains(&ResourceType::Document));
        assert!(!rules.strict_third_party);

        blocker.set_level(ShieldsLevel::Strict);
        assert!(blocker.native_rules(Some("poki.com")).unwrap().strict_third_party);

        blocker.set_site_enabled("poki.com", false);
        assert!(blocker.native_rules(Some("poki.com")).is_none());
        assert!(blocker.native_rules(Some("other.org")).is_some());

        blocker.set_level(ShieldsLevel::Off);
        assert!(blocker.native_rules(Some("other.org")).is_none());
    }

    #[test]
    fn webkit_rules_follow_level_and_site_toggle() {
        let mut blocker = ContentBlocker::default();
        let rules = blocker
            .webkit_rules(Some("poki.com"))
            .expect("standard has rules");
        let parsed: Vec<serde_json::Value> = serde_json::from_str(&rules).unwrap();
        assert!(parsed.len() >= 10);
        assert!(rules.contains("doubleclick"));
        assert!(!rules.contains("third-party"));

        blocker.set_level(ShieldsLevel::Strict);
        let strict = blocker.webkit_rules(Some("poki.com")).unwrap();
        assert!(strict.contains("third-party"));

        blocker.set_site_enabled("poki.com", false);
        assert!(blocker.webkit_rules(Some("poki.com")).is_none());
        assert!(blocker.webkit_rules(Some("other.org")).is_some());

        blocker.set_level(ShieldsLevel::Off);
        assert!(blocker.webkit_rules(Some("other.org")).is_none());
    }

    #[test]
    fn webkit_rules_keep_first_party_documents_and_limit_strict_third_party_blocking() {
        let mut blocker = ContentBlocker::default();

        let standard: Vec<serde_json::Value> =
            serde_json::from_str(&blocker.webkit_rules(None).unwrap()).unwrap();
        assert!(standard.iter().all(|rule| {
            rule["trigger"]["resource-type"]
                .as_array()
                .is_some_and(|types| !types.iter().any(|kind| kind == "document"))
        }));

        blocker.set_level(ShieldsLevel::Strict);
        let strict: Vec<serde_json::Value> =
            serde_json::from_str(&blocker.webkit_rules(None).unwrap()).unwrap();

        let third_party = strict
            .iter()
            .find(|rule| {
                rule["trigger"]["load-type"]
                    .as_array()
                    .is_some_and(|types| types.iter().any(|kind| kind == "third-party"))
            })
            .expect("Strikt muss eine Drittanbieter-Regel enthalten");

        let resource_types = third_party["trigger"]["resource-type"]
            .as_array()
            .expect("Ressourcentypen müssen angegeben sein");
        assert!(resource_types.iter().any(|kind| kind == "script"));
        assert!(resource_types.iter().any(|kind| kind == "document"));
        assert_eq!(third_party["trigger"]["url-filter"], ".*");
        assert_eq!(third_party["action"]["type"], "block");

        // Die zusätzliche Strikt-Regel darf nicht die normalen Regeln ersetzen.
        assert!(strict.len() > standard.len());
    }

    #[test]
    fn webkit_rule_regex_matches_host_and_subdomains_only() {
        let blocker = ContentBlocker::default();
        let rules = blocker.webkit_rules(None).unwrap();
        let parsed: Vec<serde_json::Value> = serde_json::from_str(&rules).unwrap();
        let filter = parsed
            .iter()
            .map(|rule| rule["trigger"]["url-filter"].as_str().unwrap())
            .find(|f| f.contains("hotjar"))
            .unwrap();
        // Der Ausdruck muss als gültiges JSON-String-Escape ankommen: ein Backslash vor dem Punkt.
        assert!(filter.contains("hotjar\\.com"), "{filter}");
        assert!(filter.starts_with("^[a-z]+://"));
    }

    use super::*;

    fn url(value: &str) -> Url {
        Url::parse(value).unwrap()
    }

    #[test]
    fn empty_input_opens_start_page() {
        assert_eq!(
            resolve_input("  ", SearchEngine::default()),
            NavTarget::Internal("andromeda://start".into())
        );
    }

    #[test]
    fn domains_become_https_urls() {
        let target = resolve_input("example.com/pfad", SearchEngine::default());
        assert_eq!(target, NavTarget::Web(url("https://example.com/pfad")));
    }

    #[test]
    fn localhost_and_ip_use_http() {
        assert_eq!(
            resolve_input("localhost:5173", SearchEngine::default()),
            NavTarget::Web(url("http://localhost:5173/"))
        );
        assert_eq!(
            resolve_input("192.168.0.1", SearchEngine::default()),
            NavTarget::Web(url("http://192.168.0.1/"))
        );
    }

    #[test]
    fn plain_words_become_searches() {
        let NavTarget::Search(found) =
            resolve_input("rust browser bauen", SearchEngine::DuckDuckGo)
        else {
            panic!("Suche erwartet");
        };
        assert_eq!(found.host_str(), Some("duckduckgo.com"));
        assert!(found.query().unwrap().contains("rust+browser+bauen"));
    }

    #[test]
    fn search_engine_is_selectable() {
        let NavTarget::Search(found) = resolve_input("hallo", SearchEngine::Brave) else {
            panic!("Suche erwartet");
        };
        assert_eq!(found.host_str(), Some("search.brave.com"));
    }

    #[test]
    fn invalid_tld_is_a_search() {
        assert!(matches!(
            resolve_input("datei.x1", SearchEngine::default()),
            NavTarget::Search(_)
        ));
    }

    #[test]
    fn internal_pages_are_kept() {
        assert_eq!(
            resolve_input("andromeda://settings", SearchEngine::default()),
            NavTarget::Internal("andromeda://settings".into())
        );
    }

    #[test]
    fn tracking_params_are_removed_but_others_kept() {
        let cleaned =
            strip_tracking_params(&url("https://shop.test/p?id=7&utm_source=x&fbclid=abc"));
        assert_eq!(cleaned.as_str(), "https://shop.test/p?id=7");

        let only_tracking = strip_tracking_params(&url("https://shop.test/p?gclid=1"));
        assert_eq!(only_tracking.as_str(), "https://shop.test/p");
    }

    #[test]
    fn https_upgrade_skips_local_hosts() {
        assert_eq!(
            upgrade_to_https(&url("http://example.com/a")).scheme(),
            "https"
        );
        assert_eq!(
            upgrade_to_https(&url("http://localhost:3000/")).scheme(),
            "http"
        );
        assert_eq!(upgrade_to_https(&url("http://10.0.0.5/")).scheme(), "http");
    }

    #[test]
    fn blocker_blocks_listed_hosts_and_subdomains() {
        let blocker = ContentBlocker::default();
        let source = url("https://news.test/");

        assert_eq!(
            blocker.evaluate(
                &url("https://ads.doubleclick.net/x.js"),
                &source,
                ResourceType::Script
            ),
            Verdict::Block(BlockReason::Listed)
        );
        assert_eq!(
            blocker.evaluate(
                &url("https://cdn.news.test/app.js"),
                &source,
                ResourceType::Script
            ),
            Verdict::Allow
        );
    }

    #[test]
    fn documents_are_never_blocked() {
        let blocker = ContentBlocker::default();
        assert_eq!(
            blocker.evaluate(
                &url("https://doubleclick.net/"),
                &url("https://doubleclick.net/"),
                ResourceType::Document
            ),
            Verdict::Allow
        );
    }

    #[test]
    fn shields_off_and_per_site_toggle_allow_everything() {
        let mut blocker = ContentBlocker::default();
        let ad = url("https://doubleclick.net/a.js");
        let source = url("https://www.news.test/");

        blocker.set_site_enabled("www.news.test", false);
        assert_eq!(
            blocker.evaluate(&ad, &source, ResourceType::Script),
            Verdict::Allow
        );

        blocker.set_site_enabled("news.test", true);
        assert!(matches!(
            blocker.evaluate(&ad, &source, ResourceType::Script),
            Verdict::Block(_)
        ));

        blocker.set_level(ShieldsLevel::Off);
        assert_eq!(
            blocker.evaluate(&ad, &source, ResourceType::Script),
            Verdict::Allow
        );
    }

    #[test]
    fn strict_blocks_third_party_scripts_only() {
        let mut blocker = ContentBlocker::default();
        blocker.set_level(ShieldsLevel::Strict);
        let source = url("https://news.test/");

        assert_eq!(
            blocker.evaluate(
                &url("https://cdn.other.test/a.js"),
                &source,
                ResourceType::Script
            ),
            Verdict::Block(BlockReason::ThirdParty)
        );
        assert_eq!(
            blocker.evaluate(
                &url("https://cdn.other.test/a.png"),
                &source,
                ResourceType::Image
            ),
            Verdict::Allow
        );
        assert_eq!(
            blocker.evaluate(
                &url("https://static.news.test/a.js"),
                &source,
                ResourceType::Script
            ),
            Verdict::Allow
        );
    }

    #[test]
    fn check_counts_blocked_requests() {
        let mut blocker = ContentBlocker::default();
        let source = url("https://news.test/");

        blocker.check(
            &url("https://hotjar.com/h.js"),
            &source,
            ResourceType::Script,
        );
        blocker.check(
            &url("https://news.test/app.js"),
            &source,
            ResourceType::Script,
        );

        assert_eq!(blocker.blocked_count(), 1);
    }

    #[test]
    fn filter_lists_in_several_formats_are_parsed() {
        let mut blocker = ContentBlocker::default();
        let before = blocker.rule_count();

        let added = blocker.load_filter_list(
            "! Kommentar\n# Kommentar\n[Adblock]\n||tracker-one.test^$third-party\n0.0.0.0 tracker-two.test\n127.0.0.1 localhost\nplain.test\n\n",
        );

        assert_eq!(added, 3);
        assert_eq!(blocker.rule_count(), before + 3);
        assert!(blocker.host_is_listed("tracker-two.test"));
        assert!(!blocker.host_is_listed("localhost"));
    }

    #[test]
    fn registrable_domain_handles_second_level_suffixes() {
        assert_eq!(registrable_domain("www.example.com"), "example.com");
        assert_eq!(registrable_domain("shop.example.co.uk"), "example.co.uk");
        assert_eq!(registrable_domain("example.com"), "example.com");
    }
}
