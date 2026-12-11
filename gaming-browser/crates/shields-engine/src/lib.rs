//! Andromeda Shields Engine — privacy and security engine, inspired by Brave Shields.
//!
//! Four layers of protection, all enabled by default:
//! 1. Ad blocking — blocks requests to known ad-serving domains.
//! 2. Tracker blocking — blocks third-party tracker domains.
//! 3. HTTPS upgrade — upgrades http:// to https:// for known hosts.
//! 4. Fingerprinting protection — blocks known fingerprinting scripts.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShieldSettings {
    pub block_ads: bool,
    pub block_trackers: bool,
    pub enforce_https: bool,
    pub block_fingerprinting: bool,
}

impl Default for ShieldSettings {
    fn default() -> Self {
        Self::full()
    }
}

impl ShieldSettings {
    pub fn full() -> Self {
        Self { block_ads: true, block_trackers: true, enforce_https: true, block_fingerprinting: true }
    }
    pub fn disabled() -> Self {
        Self { block_ads: false, block_trackers: false, enforce_https: false, block_fingerprinting: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequestKind { MainFrame, SubFrame, Resource }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShieldRequest {
    pub url: String,
    pub source_url: String,
    pub kind: RequestKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShieldDecision {
    Allow,
    Block(BlockReason),
    UpgradeToHttps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockReason { Ad, Tracker, Fingerprinting }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterRule {
    pub domain: String,
    pub path_contains: Option<String>,
}

impl FilterRule {
    pub fn matches_host(&self, host: &str) -> bool {
        if let Some(rest) = self.domain.strip_prefix("*.") {
            host == rest || host.ends_with(&format!(".{rest}"))
        } else {
            host == self.domain.as_str() || host.ends_with(&format!(".{}", self.domain))
        }
    }
    pub fn matches_url(&self, url: &str) -> bool {
        if !self.matches_host(&extract_host(url)) { return false; }
        match &self.path_contains { Some(n) => url.contains(n), None => true }
    }
}

pub fn extract_host(url: &str) -> String {
    let after = url.split("://").nth(1).unwrap_or(url);
    let auth = after.split(['/', '?', '#']).next().unwrap_or(after);
    let host = auth.split('@').last().unwrap_or(auth);
    host.split(':').next().unwrap_or(host).to_lowercase()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterList { pub name: String, pub category: FilterCategory, pub rules: Vec<FilterRule> }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterCategory { Ads, Trackers, Fingerprinting }

#[derive(Debug, Clone, Default)]
pub struct ShieldEngine {
    ad_rules: Vec<FilterRule>,
    tracker_rules: Vec<FilterRule>,
    fingerprinting_rules: Vec<FilterRule>,
    https_upgrade_hosts: HashSet<String>,
    site_overrides: Vec<(String, ShieldSettings)>,
}

impl ShieldEngine {
    pub fn with_builtin_lists() -> Self {
        let mut e = Self::default();
        for list in builtin_filter_lists() { e.add_list(list); }
        for host in builtin_https_upgrade_hosts() { e.https_upgrade_hosts.insert(host); }
        e
    }
    pub fn add_list(&mut self, list: FilterList) {
        let target = match list.category {
            FilterCategory::Ads => &mut self.ad_rules,
            FilterCategory::Trackers => &mut self.tracker_rules,
            FilterCategory::Fingerprinting => &mut self.fingerprinting_rules,
        };
        target.extend(list.rules);
    }
    pub fn add_https_upgrade_host(&mut self, host: String) { self.https_upgrade_hosts.insert(host.to_lowercase()); }
    pub fn set_site_override(&mut self, host: String, s: ShieldSettings) {
        if let Some(e) = self.site_overrides.iter_mut().find(|(h, _)| *h == host) { e.1 = s; }
        else { self.site_overrides.push((host, s)); }
    }
    pub fn remove_site_override(&mut self, host: &str) { self.site_overrides.retain(|(h, _)| h != host); }
    pub fn settings_for_host(&self, host: &str, defaults: ShieldSettings) -> ShieldSettings {
        self.site_overrides.iter().find(|(h, _)| h == host).map(|(_, s)| *s).unwrap_or(defaults)
    }
    pub fn evaluate(&self, request: &ShieldRequest, defaults: ShieldSettings) -> ShieldDecision {
        let src = if request.source_url.is_empty() { String::new() } else { extract_host(&request.source_url) };
        let settings = self.settings_for_host(&src, defaults);
        if settings.block_ads && self.matches_any(&self.ad_rules, &request.url) { return ShieldDecision::Block(BlockReason::Ad); }
        if settings.block_trackers && request.kind != RequestKind::MainFrame && !src.is_empty()
            && self.is_third_party(&request.url, &src) && self.matches_any(&self.tracker_rules, &request.url) {
            return ShieldDecision::Block(BlockReason::Tracker);
        }
        if settings.block_fingerprinting && request.kind != RequestKind::MainFrame && !src.is_empty()
            && self.is_third_party(&request.url, &src) && self.matches_any(&self.fingerprinting_rules, &request.url) {
            return ShieldDecision::Block(BlockReason::Fingerprinting);
        }
        if settings.enforce_https && self.try_https_upgrade(&request.url).is_some() { return ShieldDecision::UpgradeToHttps; }
        ShieldDecision::Allow
    }
    fn matches_any(&self, rules: &[FilterRule], url: &str) -> bool { rules.iter().any(|r| r.matches_url(url)) }
    fn is_third_party(&self, url: &str, src: &str) -> bool {
        let h = extract_host(url); h != src && !h.ends_with(&format!(".{src}"))
    }
    fn try_https_upgrade(&self, url: &str) -> Option<String> {
        if !url.starts_with("http://") { return None; }
        let host = extract_host(url);
        if self.https_upgrade_hosts.contains(&host) { Some(url.replacen("http://", "https://", 1)) } else { None }
    }
    pub fn upgrade_url(&self, url: &str) -> Option<String> { self.try_https_upgrade(url) }
    pub fn ad_rule_count(&self) -> usize { self.ad_rules.len() }
    pub fn tracker_rule_count(&self) -> usize { self.tracker_rules.len() }
    pub fn fingerprinting_rule_count(&self) -> usize { self.fingerprinting_rules.len() }
    pub fn https_upgrade_count(&self) -> usize { self.https_upgrade_hosts.len() }
}

pub fn builtin_filter_lists() -> Vec<FilterList> {
    vec![
        FilterList { name: "Andromeda Ad Blocklist".into(), category: FilterCategory::Ads, rules: ad_rules() },
        FilterList { name: "Andromeda Tracker Blocklist".into(), category: FilterCategory::Trackers, rules: tracker_rules() },
        FilterList { name: "Andromeda Fingerprinting Blocklist".into(), category: FilterCategory::Fingerprinting, rules: fingerprinting_rules() },
    ]
}

fn ad_rules() -> Vec<FilterRule> {
    let domains = ["doubleclick.net", "*.doubleclick.net", "googlesyndication.com", "googletagservices.com",
        "adnxs.com", "*.adnxs.com", "adsystem.com", "adsrvr.org", "adroll.com", "*.adroll.com",
        "taboola.com", "*.taboola.com", "outbrain.com", "*.outbrain.com", "criteo.com", "*.criteo.com",
        "pubmatic.com", "*.pubmatic.com", "rubiconproject.com", "*.rubiconproject.com", "moatads.com", "*.moatads.com"];
    domains.iter().map(|d| FilterRule { domain: d.to_string(), path_contains: None }).collect()
}

fn tracker_rules() -> Vec<FilterRule> {
    let domains = ["google-analytics.com", "*.google-analytics.com", "googletagmanager.com",
        "facebook.net", "*.facebook.net", "connect.facebook.net",
        "hotjar.com", "*.hotjar.com", "mixpanel.com", "*.mixpanel.com",
        "segment.com", "*.segment.io", "amplitude.com", "*.amplitude.com",
        "fullstory.com", "*.fullstory.com", "scorecardresearch.com", "*.scorecardresearch.com",
        "quantserve.com", "*.quantserve.com", "chartbeat.com", "*.chartbeat.com", "newrelic.com", "*.newrelic.com"];
    domains.iter().map(|d| FilterRule { domain: d.to_string(), path_contains: None }).collect()
}

fn fingerprinting_rules() -> Vec<FilterRule> {
    let domains = ["fingerprintjs.com", "*.fingerprintjs.com", "fpcdn.io", "*.fpcdn.io",
        "iovation.com", "*.iovation.com", "deviceatlas.com", "*.deviceatlas.com"];
    domains.iter().map(|d| FilterRule { domain: d.to_string(), path_contains: None }).collect()
}

fn builtin_https_upgrade_hosts() -> Vec<String> {
    vec!["google.com","www.google.com","youtube.com","www.youtube.com","github.com","wikipedia.org",
    "en.wikipedia.org","stackoverflow.com","reddit.com","www.reddit.com","twitter.com","x.com",
    "facebook.com","www.facebook.com","instagram.com","www.instagram.com","linkedin.com",
    "www.linkedin.com","amazon.com","www.amazon.com","microsoft.com","www.microsoft.com",
    "apple.com","www.apple.com","mozilla.org","www.mozilla.org"].into_iter().map(String::from).collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteBlockCount { pub ads: u32, pub trackers: u32, pub fingerprinting: u32, pub https_upgrades: u32 }

impl SiteBlockCount {
    pub fn total(&self) -> u32 { self.ads + self.trackers + self.fingerprinting + self.https_upgrades }
    pub fn record(&mut self, decision: &ShieldDecision) {
        match decision {
            ShieldDecision::Block(BlockReason::Ad) => self.ads += 1,
            ShieldDecision::Block(BlockReason::Tracker) => self.trackers += 1,
            ShieldDecision::Block(BlockReason::Fingerprinting) => self.fingerprinting += 1,
            ShieldDecision::UpgradeToHttps => self.https_upgrades += 1,
            ShieldDecision::Allow => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> ShieldEngine { ShieldEngine::with_builtin_lists() }
    fn req(url: &str, source: &str, kind: RequestKind) -> ShieldRequest {
        ShieldRequest { url: url.into(), source_url: source.into(), kind }
    }

    #[test]
    fn exact_domain_match() {
        let r = FilterRule { domain: "doubleclick.net".into(), path_contains: None };
        assert!(r.matches_host("doubleclick.net"));
        assert!(r.matches_host("ad.doubleclick.net"));
        assert!(!r.matches_host("evil.com"));
    }
    #[test]
    fn wildcard_subdomain_match() {
        let r = FilterRule { domain: "*.google-analytics.com".into(), path_contains: None };
        assert!(r.matches_host("google-analytics.com"));
        assert!(r.matches_host("www.google-analytics.com"));
        assert!(!r.matches_host("evil-google-analytics.com"));
    }
    #[test]
    fn extract_host_strips_scheme_path_port() {
        assert_eq!(extract_host("https://www.example.com:8080/path?q=1"), "www.example.com");
        assert_eq!(extract_host("http://sub.domain.org/page#anchor"), "sub.domain.org");
    }
    #[test]
    fn blocks_known_ad_domain() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://doubleclick.net/banner.js", "https://example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Block(BlockReason::Ad));
    }
    #[test]
    fn blocks_ad_subdomain() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://ad.doubleclick.net/banner.js", "https://example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Block(BlockReason::Ad));
    }
    #[test]
    fn allows_non_ad_domain() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://cdn.example.com/script.js", "https://example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Allow);
    }
    #[test]
    fn blocks_google_analytics_tracker() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://www.google-analytics.com/analytics.js", "https://example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Block(BlockReason::Tracker));
    }
    #[test]
    fn blocks_facebook_pixel() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://connect.facebook.net/en_US/fbevents.js", "https://shop.example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Block(BlockReason::Tracker));
    }
    #[test]
    fn does_not_block_first_party_tracker() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://google-analytics.com/analytics.js", "https://google-analytics.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Allow);
    }
    #[test]
    fn does_not_block_main_frame_as_tracker() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://google-analytics.com/analytics.js", "https://example.com", RequestKind::MainFrame), ShieldSettings::full()),
            ShieldDecision::Allow);
    }
    #[test]
    fn blocks_fingerprintjs_script() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://fingerprintjs.com/v4/fingerprint.js", "https://example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Block(BlockReason::Fingerprinting));
    }
    #[test]
    fn upgrades_http_to_https_for_known_host() {
        let e = engine();
        assert_eq!(e.evaluate(&req("http://www.google.com/search?q=test", "", RequestKind::MainFrame), ShieldSettings::full()),
            ShieldDecision::UpgradeToHttps);
    }
    #[test]
    fn does_not_upgrade_unknown_http_host() {
        let e = engine();
        assert_eq!(e.evaluate(&req("http://internal.local/site", "", RequestKind::MainFrame), ShieldSettings::full()),
            ShieldDecision::Allow);
    }
    #[test]
    fn upgrade_url_returns_https_version() {
        let e = engine();
        assert_eq!(e.upgrade_url("http://www.google.com/search"), Some("https://www.google.com/search".into()));
        assert_eq!(e.upgrade_url("https://www.google.com/"), None);
    }
    #[test]
    fn site_override_disables_ad_blocking_for_one_site() {
        let mut e = engine();
        e.set_site_override("partner.example.com".into(), ShieldSettings { block_ads: false, block_trackers: true, enforce_https: true, block_fingerprinting: true });
        assert_eq!(e.evaluate(&req("https://doubleclick.net/banner.js", "https://partner.example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Allow);
    }
    #[test]
    fn site_override_only_applies_to_matching_host() {
        let mut e = engine();
        e.set_site_override("partner.example.com".into(), ShieldSettings::disabled());
        assert_eq!(e.evaluate(&req("https://doubleclick.net/banner.js", "https://other.example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Block(BlockReason::Ad));
    }
    #[test]
    fn remove_site_override_reverts_to_defaults() {
        let mut e = engine();
        e.set_site_override("example.com".into(), ShieldSettings::disabled());
        e.remove_site_override("example.com");
        assert_eq!(e.evaluate(&req("https://doubleclick.net/banner.js", "https://example.com", RequestKind::Resource), ShieldSettings::full()),
            ShieldDecision::Block(BlockReason::Ad));
    }
    #[test]
    fn disabled_shields_allow_everything() {
        let e = engine();
        assert_eq!(e.evaluate(&req("https://doubleclick.net/banner.js", "https://example.com", RequestKind::Resource), ShieldSettings::disabled()),
            ShieldDecision::Allow);
    }
    #[test]
    fn block_counter_accumulates() {
        let mut c = SiteBlockCount::default();
        c.record(&ShieldDecision::Block(BlockReason::Ad));
        c.record(&ShieldDecision::Block(BlockReason::Ad));
        c.record(&ShieldDecision::Block(BlockReason::Tracker));
        c.record(&ShieldDecision::Block(BlockReason::Fingerprinting));
        c.record(&ShieldDecision::UpgradeToHttps);
        c.record(&ShieldDecision::Allow);
        assert_eq!(c.ads, 2);
        assert_eq!(c.trackers, 1);
        assert_eq!(c.fingerprinting, 1);
        assert_eq!(c.https_upgrades, 1);
        assert_eq!(c.total(), 5);
    }
    #[test]
    fn engine_reports_rule_counts() {
        let e = engine();
        assert!(e.ad_rule_count() > 0);
        assert!(e.tracker_rule_count() > 0);
        assert!(e.fingerprinting_rule_count() > 0);
        assert!(e.https_upgrade_count() > 0);
    }
    #[test]
    fn builtin_lists_are_non_empty() {
        let lists = builtin_filter_lists();
        assert_eq!(lists.len(), 3);
        assert!(lists.iter().all(|l| !l.rules.is_empty()));
    }
}
