use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadPolicy {
    pub max_bytes_per_second: Option<u64>,
    pub pause_during_gameplay: bool,
}

impl DownloadPolicy {
    pub fn effective_limit(self, game_mode_enabled: bool) -> Option<u64> {
        if game_mode_enabled && self.pause_during_gameplay {
            Some(0)
        } else {
            self.max_bytes_per_second
        }
    }
}

// === Bandwidth limiter (Opera GX Network Limiter) ==============================
//
// `BandwidthLimit` caps browser-side *download* throughput. It MUST NOT be
// advertised as a game-ping guarantee: the engine shapes only the browser's
// own downloads, not OS-level traffic. The product target explicitly forbids
// claiming network shaping as a ping feature without a separately reviewed
// Windows networking design.

/// Browser-wide bandwidth limit in bytes/sec. `None` means unlimited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BandwidthLimit {
    pub bytes_per_second: Option<u64>,
}

impl BandwidthLimit {
    pub fn unlimited() -> Self {
        Self {
            bytes_per_second: None,
        }
    }

    pub fn capped(bytes_per_second: u64) -> Self {
        Self {
            bytes_per_second: Some(bytes_per_second),
        }
    }

    pub fn is_unlimited(self) -> bool {
        self.bytes_per_second.is_none()
    }
}

/// Profile-driven network behaviour. The GamingPriority profile throttles
/// downloads aggressively while preserving latency-sensitive tab traffic
/// (WebRTC, active media) where the engine supports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NetworkProfile {
    /// Throttle downloads; protect latency-sensitive flows. Default in Game Mode.
    #[default]
    GamingPriority,
    /// Reasonable default outside Game Mode: downloads proceed but yield.
    Balanced,
    /// No shaping. User opt-in only.
    Unlimited,
}

impl NetworkProfile {
    /// Per-profile default bandwidth cap (bytes/sec), used when the user
    /// has not set an explicit override.
    pub fn default_limit(self) -> BandwidthLimit {
        match self {
            Self::GamingPriority => BandwidthLimit::capped(1_000_000), // 1 MB/s
            Self::Balanced => BandwidthLimit::capped(5_000_000),       // 5 MB/s
            Self::Unlimited => BandwidthLimit::unlimited(),
        }
    }
}

/// Combine the user override with the profile default. A `Some` value in
/// the override replaces the default; a `None` value keeps the default.
pub fn effective_bandwidth(
    profile: NetworkProfile,
    user_override: BandwidthLimit,
) -> BandwidthLimit {
    if user_override.bytes_per_second.is_some() {
        user_override
    } else {
        profile.default_limit()
    }
}

/// Per-tab throttle in bytes/sec. The browser-wide limit is distributed
/// equally across `active_download_tabs`, with a floor of
/// `floor_bytes_per_second` so a single tab still makes progress.
///
/// Foreground / media / pinned tabs are NOT throttled under this model;
/// they are protected by the resource manager. This function only models
/// the per-tab cap; the host decides which tabs count as "active download"
/// tabs based on its signals.
pub fn per_tab_throttle(
    browser_limit: BandwidthLimit,
    active_download_tabs: u32,
    floor_bytes_per_second: u64,
) -> BandwidthLimit {
    let Some(total) = browser_limit.bytes_per_second else {
        return BandwidthLimit::unlimited();
    };
    if active_download_tabs == 0 {
        return BandwidthLimit::capped(0);
    }
    let per_tab = total / u64::from(active_download_tabs);
    let capped = per_tab.max(floor_bytes_per_second);
    BandwidthLimit::capped(capped)
}

// === Download scheduling ======================================================

/// Priority for queued downloads. Higher-priority items are scheduled first
/// when the active download budget is exhausted. `Ord` is derived so the
/// host can sort a queue directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum DownloadPriority {
    #[default]
    Background,
    Normal,
    UserInitiated,
}

/// A scheduled download entry. `paused` overrides everything else.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DownloadSchedule {
    pub priority: DownloadPriority,
    pub paused: bool,
}

impl DownloadSchedule {
    pub fn new(priority: DownloadPriority) -> Self {
        Self {
            priority,
            paused: false,
        }
    }

    /// True when this download should be allowed to start NOW under the
    /// given game-mode context. While game mode is on, only
    /// `UserInitiated` downloads proceed; `Normal` and `Background`
    /// downloads are deferred until game mode ends. Paused downloads
    /// never start.
    pub fn should_start_now(&self, game_mode_enabled: bool) -> bool {
        if self.paused {
            return false;
        }
        if game_mode_enabled && self.priority < DownloadPriority::UserInitiated {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gameplay_pause_is_explicit_and_does_not_claim_to_shape_game_ping() {
        let policy = DownloadPolicy {
            max_bytes_per_second: Some(2_000_000),
            pause_during_gameplay: true,
        };
        assert_eq!(policy.effective_limit(true), Some(0));
        assert_eq!(policy.effective_limit(false), Some(2_000_000));
    }

    // --- Bandwidth limiter + profiles ----------------------------------------

    #[test]
    fn profile_defaults_set_progressive_caps() {
        assert_eq!(
            NetworkProfile::GamingPriority.default_limit(),
            BandwidthLimit::capped(1_000_000)
        );
        assert_eq!(
            NetworkProfile::Balanced.default_limit(),
            BandwidthLimit::capped(5_000_000)
        );
        assert_eq!(
            NetworkProfile::Unlimited.default_limit(),
            BandwidthLimit::unlimited()
        );
    }

    #[test]
    fn user_override_replaces_profile_default_only_when_some() {
        let limit = effective_bandwidth(
            NetworkProfile::GamingPriority,
            BandwidthLimit::capped(500_000),
        );
        assert_eq!(limit, BandwidthLimit::capped(500_000));

        let limit =
            effective_bandwidth(NetworkProfile::GamingPriority, BandwidthLimit::unlimited());
        assert_eq!(limit, BandwidthLimit::capped(1_000_000));
    }

    #[test]
    fn unlimited_browser_limit_means_unlimited_per_tab() {
        let per_tab = per_tab_throttle(BandwidthLimit::unlimited(), 4, 100_000);
        assert!(per_tab.is_unlimited());
    }

    #[test]
    fn per_tab_throttle_divides_bandwidth_evenly() {
        let per_tab = per_tab_throttle(BandwidthLimit::capped(4_000_000), 4, 50_000);
        assert_eq!(per_tab, BandwidthLimit::capped(1_000_000));
    }

    #[test]
    fn per_tab_throttle_applies_floor_when_division_drops_below() {
        let per_tab = per_tab_throttle(BandwidthLimit::capped(100_000), 10, 50_000);
        assert_eq!(per_tab, BandwidthLimit::capped(50_000));
    }

    #[test]
    fn per_tab_throttle_with_zero_active_tabs_blocks_downloads() {
        let per_tab = per_tab_throttle(BandwidthLimit::capped(1_000_000), 0, 50_000);
        assert_eq!(per_tab, BandwidthLimit::capped(0));
    }

    // --- Download scheduling -------------------------------------------------

    #[test]
    fn paused_downloads_never_start() {
        let schedule = DownloadSchedule {
            priority: DownloadPriority::UserInitiated,
            paused: true,
        };
        assert!(!schedule.should_start_now(false));
        assert!(!schedule.should_start_now(true));
    }

    #[test]
    fn background_and_normal_downloads_are_deferred_in_game_mode() {
        let bg = DownloadSchedule::new(DownloadPriority::Background);
        let normal = DownloadSchedule::new(DownloadPriority::Normal);
        let user = DownloadSchedule::new(DownloadPriority::UserInitiated);

        assert!(!bg.should_start_now(true));
        assert!(!normal.should_start_now(true));
        assert!(user.should_start_now(true));

        // Outside game mode, all non-paused downloads may proceed.
        assert!(bg.should_start_now(false));
        assert!(normal.should_start_now(false));
        assert!(user.should_start_now(false));
    }

    #[test]
    fn download_priority_ordering_is_monotonic() {
        assert!(DownloadPriority::Background < DownloadPriority::Normal);
        assert!(DownloadPriority::Normal < DownloadPriority::UserInitiated);
    }

    #[test]
    fn download_priority_default_is_background() {
        assert_eq!(DownloadPriority::default(), DownloadPriority::Background);
    }

    #[test]
    fn download_schedule_default_is_background_and_unpaused() {
        let schedule = DownloadSchedule::default();
        assert_eq!(schedule.priority, DownloadPriority::Background);
        assert!(!schedule.paused);
    }
}
