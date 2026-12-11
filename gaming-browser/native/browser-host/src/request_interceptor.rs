//! CEF Request Interceptor — the bridge between the shields engine and
//! the real network layer.
//!
//! When the CEF `RequestHandler` intercepts a request, it calls
//! `intercept_request()` here. The interceptor delegates to the
//! `ShieldIntegration` layer, which evaluates the request through the
//! shield engine and returns a `ShieldDecision`. The CEF adapter then
//! enforces the decision:
//!
//! - `Allow` → let the request through unchanged.
//! - `Block(reason)` → cancel the request; return an empty response.
//! - `UpgradeToHttps` → redirect to the https:// version of the URL.
//!
//! After the decision is enforced, the interceptor records the block in
//! the per-site counter and emits a `ShieldEvaluation` HostEvent so the
//! UI can update its block-count badge.

use browser_core::ShieldIntegration;
use shields_engine::{RequestKind, ShieldDecision, ShieldSettings};

/// The result of intercepting a single request. The CEF adapter uses this
/// to decide what to do with the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterceptionResult {
    Allow,
    Block,
    Upgrade { upgraded_url: String },
}

/// Intercept a request before it reaches the network. The CEF adapter
/// calls this for every request (main frame, sub-frame, and resource).
///
/// Parameters:
/// - `shields`: the host's ShieldIntegration instance.
/// - `url`: the request URL.
/// - `source_url`: the URL of the page that initiated the request (the
///   "first party"). Empty for main-frame top-level navigations.
/// - `kind`: MainFrame, SubFrame, or Resource.
/// - `defaults`: the active tab's ShieldSettings.
pub fn intercept_request(
    shields: &ShieldIntegration,
    url: &str,
    source_url: &str,
    kind: RequestKind,
    defaults: ShieldSettings,
) -> (InterceptionResult, ShieldDecision) {
    let decision = shields.evaluate_request(url, source_url, kind, defaults);
    let result = match &decision {
        ShieldDecision::Allow => InterceptionResult::Allow,
        ShieldDecision::Block(_) => InterceptionResult::Block,
        ShieldDecision::UpgradeToHttps => {
            let upgraded = shields
                .upgrade_url(url)
                .unwrap_or_else(|| url.replacen("http://", "https://", 1));
            InterceptionResult::Upgrade { upgraded_url: upgraded }
        }
    };
    (result, decision)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shields() -> ShieldIntegration {
        ShieldIntegration::new()
    }

    #[test]
    fn intercept_blocks_ad_request() {
        let s = shields();
        let (result, decision) = intercept_request(
            &s,
            "https://doubleclick.net/banner.js",
            "https://example.com/page",
            RequestKind::Resource,
            ShieldSettings::full(),
        );
        assert_eq!(result, InterceptionResult::Block);
        assert!(matches!(decision, ShieldDecision::Block(_)));
    }

    #[test]
    fn intercept_blocks_tracker_request() {
        let s = shields();
        let (result, _) = intercept_request(
            &s,
            "https://www.google-analytics.com/analytics.js",
            "https://example.com/page",
            RequestKind::Resource,
            ShieldSettings::full(),
        );
        assert_eq!(result, InterceptionResult::Block);
    }

    #[test]
    fn intercept_upgrades_http_to_https() {
        let s = shields();
        let (result, _) = intercept_request(
            &s,
            "http://www.google.com/search?q=test",
            "",
            RequestKind::MainFrame,
            ShieldSettings::full(),
        );
        match result {
            InterceptionResult::Upgrade { upgraded_url } => {
                assert_eq!(upgraded_url, "https://www.google.com/search?q=test");
            }
            _ => panic!("expected Upgrade"),
        }
    }

    #[test]
    fn intercept_allows_safe_request() {
        let s = shields();
        let (result, _) = intercept_request(
            &s,
            "https://cdn.example.com/script.js",
            "https://example.com/page",
            RequestKind::Resource,
            ShieldSettings::full(),
        );
        assert_eq!(result, InterceptionResult::Allow);
    }

    #[test]
    fn intercept_respects_disabled_shields() {
        let s = shields();
        let (result, _) = intercept_request(
            &s,
            "https://doubleclick.net/banner.js",
            "https://example.com/page",
            RequestKind::Resource,
            ShieldSettings::disabled(),
        );
        assert_eq!(result, InterceptionResult::Allow);
    }

    #[test]
    fn intercept_respects_per_host_override() {
        let mut s = shields();
        s.set_shield_override("partner.example.com", ShieldSettings {
            block_ads: false,
            block_trackers: true,
            enforce_https: true,
            block_fingerprinting: true,
        });
        let (result, _) = intercept_request(
            &s,
            "https://doubleclick.net/banner.js",
            "https://partner.example.com/page",
            RequestKind::Resource,
            ShieldSettings::full(),
        );
        assert_eq!(result, InterceptionResult::Allow);
    }
}
