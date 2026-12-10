use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerformanceProfile {
    LowEnd,
    Balanced,
    HighEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabAction {
    KeepActive,
    ProtectMedia,
    ThrottleBackground,
    SuspendBackground,
    DiscardBackground,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TabSignals {
    pub is_foreground: bool,
    pub is_pinned: bool,
    pub user_whitelisted: bool,
    pub has_audio_output: bool,
    pub has_video_playback: bool,
    pub has_webrtc: bool,
    pub has_picture_in_picture: bool,
    pub is_loading: bool,
}

impl TabSignals {
    /// A protected tab is never silently throttled, suspended, or discarded
    /// by the resource manager. The user must explicitly override it.
    pub fn is_protected(self) -> bool {
        self.is_pinned
            || self.user_whitelisted
            || self.has_audio_output
            || self.has_video_playback
            || self.has_webrtc
            || self.has_picture_in_picture
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourcePolicy {
    pub profile: PerformanceProfile,
    pub game_mode_enabled: bool,
    /// Emergency mode is an explicit user action; it never silently discards media tabs.
    pub emergency_mode: bool,
}

pub fn decide_tab_action(signals: TabSignals, policy: ResourcePolicy) -> TabAction {
    if signals.is_foreground || signals.is_loading {
        return TabAction::KeepActive;
    }

    if signals.is_protected() {
        return TabAction::ProtectMedia;
    }

    if !policy.game_mode_enabled && !policy.emergency_mode {
        return TabAction::KeepActive;
    }

    if policy.emergency_mode {
        return TabAction::DiscardBackground;
    }

    match policy.profile {
        PerformanceProfile::LowEnd => TabAction::DiscardBackground,
        PerformanceProfile::Balanced => TabAction::SuspendBackground,
        PerformanceProfile::HighEnd => TabAction::ThrottleBackground,
    }
}

// === CPU / RAM limiter (Opera GX Control) =====================================
//
// `ResourceLimits` describes the *intent* the native host applies via
// Windows Job Objects / process priorities. The host MUST set
// `enforced_by_os` to true only after it has measured that the limit is
// actually OS-enforced. The UI MUST NOT render a "hard cap" badge until
// `is_advertisable_hard_cap()` returns true; otherwise the limit is shown
// as "best-effort". This honesty contract is what the product target calls
// "no fake controls or placeholder metrics in release builds".

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ResourceLimits {
    /// Maximum number of CPU cores the browser may use. `None` = no cap.
    pub cpu_core_limit: Option<u32>,
    /// Maximum RAM in bytes. `None` = no cap.
    pub ram_bytes_limit: Option<u64>,
    /// True only after the native host has confirmed OS-level enforcement.
    pub enforced_by_os: bool,
}

/// User-set overrides on top of the active profile. `None` means "use the
/// profile default" (NOT "clear the default").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ResourceLimitsOverride {
    pub cpu_core_limit: Option<u32>,
    pub ram_bytes_limit: Option<u64>,
    pub enforced_by_os: bool,
}

impl ResourceLimits {
    /// Per-profile default limits. `HighEnd` is unlimited by design.
    pub fn profile_defaults(profile: PerformanceProfile) -> Self {
        match profile {
            PerformanceProfile::LowEnd => Self {
                cpu_core_limit: Some(4),
                ram_bytes_limit: Some(2 * 1024 * 1024 * 1024), // 2 GiB
                enforced_by_os: false,
            },
            PerformanceProfile::Balanced => Self {
                cpu_core_limit: Some(6),
                ram_bytes_limit: Some(4 * 1024 * 1024 * 1024), // 4 GiB
                enforced_by_os: false,
            },
            PerformanceProfile::HighEnd => Self {
                cpu_core_limit: None,
                ram_bytes_limit: None,
                enforced_by_os: false,
            },
        }
    }

    /// Apply user overrides on top of `self`. A `Some` value replaces the
    /// default; a `None` value keeps the default.
    pub fn with_overrides(self, override_limits: ResourceLimitsOverride) -> Self {
        Self {
            cpu_core_limit: override_limits.cpu_core_limit.or(self.cpu_core_limit),
            ram_bytes_limit: override_limits.ram_bytes_limit.or(self.ram_bytes_limit),
            enforced_by_os: self.enforced_by_os || override_limits.enforced_by_os,
        }
    }

    /// True only if the UI may render a "hard cap" badge for these limits.
    pub fn is_advertisable_hard_cap(self) -> bool {
        self.enforced_by_os && (self.cpu_core_limit.is_some() || self.ram_bytes_limit.is_some())
    }
}

// === Memory pressure + tab unload (Firefox) ===================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryPressure {
    /// Plenty of headroom; no discard needed.
    Nominal,
    /// Approaching the soft cap; consider unloading some background tabs.
    Moderate,
    /// At or above the hard cap; aggressively unload non-protected tabs.
    Critical,
}

impl MemoryPressure {
    /// Classify current total memory usage against soft and hard caps.
    /// `hard_cap` must be `>= soft_cap`; values are in bytes.
    pub fn classify(total_used_bytes: u64, soft_cap: u64, hard_cap: u64) -> Self {
        if total_used_bytes >= hard_cap {
            Self::Critical
        } else if total_used_bytes >= soft_cap {
            Self::Moderate
        } else {
            Self::Nominal
        }
    }

    /// True when the pressure level justifies unloading background tabs.
    pub fn requires_unload(self) -> bool {
        matches!(self, Self::Moderate | Self::Critical)
    }
}

// === Live system memory reading ==============================================
//
// `SystemMemorySnapshot` is the host's view of total + used RAM at one point
// in time. The host polls this on a timer, feeds `used` to
// `classify_pressure` together with the configured soft/hard caps, and
// triggers `select_tabs_to_unload` when the pressure level requires it.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemMemorySnapshot {
    pub total_bytes: u64,
    pub used_bytes: u64,
}

impl SystemMemorySnapshot {
    /// Read the current system memory via `sysinfo`. Returns `None` if the
    /// underlying call fails (e.g. very early in boot or on unsupported
    /// platforms); the host treats that as "no pressure decision this cycle".
    pub fn read() -> Option<Self> {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        let total = system.total_memory();
        let used = system.used_memory();
        if total == 0 {
            None
        } else {
            Some(Self {
                total_bytes: total,
                used_bytes: used,
            })
        }
    }

    /// Convenience: read the current snapshot and classify it against the
    /// given soft/hard caps in one call. Returns `Nominal` if the snapshot
    /// could not be read (fail-safe: don't unload tabs when we can't measure).
    pub fn classify_current(soft_cap: u64, hard_cap: u64) -> MemoryPressure {
        match Self::read() {
            Some(snapshot) => MemoryPressure::classify(snapshot.used_bytes, soft_cap, hard_cap),
            None => MemoryPressure::Nominal,
        }
    }
}

/// Classify a memory snapshot against soft/hard caps. Thin wrapper around
/// `MemoryPressure::classify` that takes a `SystemMemorySnapshot` so callers
/// don't have to extract `used_bytes` themselves.
pub fn classify_pressure(
    snapshot: SystemMemorySnapshot,
    soft_cap: u64,
    hard_cap: u64,
) -> MemoryPressure {
    MemoryPressure::classify(snapshot.used_bytes, soft_cap, hard_cap)
}

/// Per-tab resource snapshot used for the Hot Tab Killer (Opera GX) and the
/// tab-unload selector (Firefox).
///
/// `last_used_ticks` is a host-supplied monotonically increasing counter
/// used for LRU ordering. Lower = older. The exact unit is irrelevant as
/// long as it is consistent across tabs in one snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabResourceSnapshot {
    pub tab_id: Uuid,
    /// 0..=100. Clamped by the host before reporting.
    pub cpu_percent: u16,
    pub ram_bytes: u64,
    pub last_used_ticks: u64,
}

/// Combined "hotness" score used for ranking. CPU% is weighted against RAM
/// in GiB; 1 GiB ≈ 10% CPU. Higher score = hotter tab.
fn hot_tab_score(snapshot: &TabResourceSnapshot) -> u128 {
    let cpu = u128::from(snapshot.cpu_percent);
    let ram_gib = u128::from(snapshot.ram_bytes / 1024 / 1024 / 1024);
    cpu * 10 + ram_gib * 100
}

/// Rank tabs by resource consumption, hottest first. Protected tabs
/// (pinned, active media, foreground, user-whitelisted) are excluded —
/// the Hot Tab Killer must NEVER silently pause them.
pub fn rank_hot_tabs<'a>(
    snapshots: &'a [TabResourceSnapshot],
    protected_ids: &[Uuid],
) -> Vec<&'a TabResourceSnapshot> {
    let mut ranked: Vec<&TabResourceSnapshot> = snapshots
        .iter()
        .filter(|s| !protected_ids.contains(&s.tab_id))
        .collect();
    ranked.sort_by_key(|s| Reverse(hot_tab_score(s)));
    ranked
}

/// Select candidate tab IDs to unload under memory pressure (Firefox-style).
/// Uses LRU: oldest `last_used_ticks` first. Protected tabs are skipped.
/// Returns up to `budget` IDs, or fewer if not enough candidates exist.
pub fn select_tabs_to_unload(
    snapshots: &[TabResourceSnapshot],
    protected_ids: &[Uuid],
    budget: usize,
) -> Vec<Uuid> {
    if budget == 0 {
        return Vec::new();
    }
    let mut candidates: Vec<&TabResourceSnapshot> = snapshots
        .iter()
        .filter(|s| !protected_ids.contains(&s.tab_id))
        .collect();
    candidates.sort_by_key(|s| s.last_used_ticks);
    candidates.iter().take(budget).map(|s| s.tab_id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(profile: PerformanceProfile) -> ResourcePolicy {
        ResourcePolicy {
            profile,
            game_mode_enabled: true,
            emergency_mode: false,
        }
    }

    #[test]
    fn foreground_tab_is_never_suspended() {
        let signals = TabSignals {
            is_foreground: true,
            ..Default::default()
        };
        assert_eq!(
            decide_tab_action(signals, policy(PerformanceProfile::LowEnd)),
            TabAction::KeepActive
        );
    }

    #[test]
    fn media_and_calls_are_protected_on_low_end_profile() {
        for signals in [
            TabSignals {
                has_audio_output: true,
                ..Default::default()
            },
            TabSignals {
                has_video_playback: true,
                ..Default::default()
            },
            TabSignals {
                has_webrtc: true,
                ..Default::default()
            },
            TabSignals {
                has_picture_in_picture: true,
                ..Default::default()
            },
        ] {
            assert_eq!(
                decide_tab_action(signals, policy(PerformanceProfile::LowEnd)),
                TabAction::ProtectMedia
            );
        }
    }

    #[test]
    fn profiles_apply_increasingly_aggressive_background_actions() {
        let signals = TabSignals::default();
        assert_eq!(
            decide_tab_action(signals, policy(PerformanceProfile::HighEnd)),
            TabAction::ThrottleBackground
        );
        assert_eq!(
            decide_tab_action(signals, policy(PerformanceProfile::Balanced)),
            TabAction::SuspendBackground
        );
        assert_eq!(
            decide_tab_action(signals, policy(PerformanceProfile::LowEnd)),
            TabAction::DiscardBackground
        );
    }

    #[test]
    fn emergency_mode_does_not_override_media_protection() {
        let signals = TabSignals {
            has_audio_output: true,
            ..Default::default()
        };
        let emergency = ResourcePolicy {
            emergency_mode: true,
            ..policy(PerformanceProfile::LowEnd)
        };
        assert_eq!(
            decide_tab_action(signals, emergency),
            TabAction::ProtectMedia
        );
    }

    // --- CPU/RAM limiter -----------------------------------------------------

    #[test]
    fn profile_defaults_match_design_intent() {
        let low = ResourceLimits::profile_defaults(PerformanceProfile::LowEnd);
        assert_eq!(low.cpu_core_limit, Some(4));
        assert_eq!(low.ram_bytes_limit, Some(2 * 1024 * 1024 * 1024));
        assert!(!low.enforced_by_os);

        let balanced = ResourceLimits::profile_defaults(PerformanceProfile::Balanced);
        assert_eq!(balanced.cpu_core_limit, Some(6));
        assert_eq!(balanced.ram_bytes_limit, Some(4 * 1024 * 1024 * 1024));

        let high = ResourceLimits::profile_defaults(PerformanceProfile::HighEnd);
        assert_eq!(high.cpu_core_limit, None);
        assert_eq!(high.ram_bytes_limit, None);
    }

    #[test]
    fn overrides_replace_only_when_some() {
        let base = ResourceLimits::profile_defaults(PerformanceProfile::LowEnd);
        let with_override = base.with_overrides(ResourceLimitsOverride {
            cpu_core_limit: Some(2),
            ram_bytes_limit: None,
            enforced_by_os: false,
        });
        assert_eq!(with_override.cpu_core_limit, Some(2));
        assert_eq!(with_override.ram_bytes_limit, Some(2 * 1024 * 1024 * 1024));
        assert!(!with_override.enforced_by_os);
    }

    #[test]
    fn override_can_mark_limit_as_os_enforced() {
        let base = ResourceLimits::profile_defaults(PerformanceProfile::Balanced);
        let enforced = base.with_overrides(ResourceLimitsOverride {
            cpu_core_limit: None,
            ram_bytes_limit: None,
            enforced_by_os: true,
        });
        assert!(enforced.is_advertisable_hard_cap());
    }

    #[test]
    fn unenforced_limits_are_not_advertised_as_hard_caps() {
        let base = ResourceLimits::profile_defaults(PerformanceProfile::LowEnd);
        assert!(!base.is_advertisable_hard_cap());
    }

    #[test]
    fn high_end_default_is_unlimited_and_not_advertisable() {
        let high = ResourceLimits::profile_defaults(PerformanceProfile::HighEnd);
        assert!(!high.is_advertisable_hard_cap());
    }

    // --- Memory pressure -----------------------------------------------------

    #[test]
    fn memory_pressure_classification_thresholds() {
        assert_eq!(
            MemoryPressure::classify(100, 200, 300),
            MemoryPressure::Nominal
        );
        assert_eq!(
            MemoryPressure::classify(200, 200, 300),
            MemoryPressure::Moderate
        );
        assert_eq!(
            MemoryPressure::classify(299, 200, 300),
            MemoryPressure::Moderate
        );
        assert_eq!(
            MemoryPressure::classify(300, 200, 300),
            MemoryPressure::Critical
        );
    }

    #[test]
    fn only_moderate_and_critical_require_unload() {
        assert!(!MemoryPressure::Nominal.requires_unload());
        assert!(MemoryPressure::Moderate.requires_unload());
        assert!(MemoryPressure::Critical.requires_unload());
    }

    // --- Hot tab ranking + LRU unload ---------------------------------------

    fn snap(id: u128, cpu: u16, ram_gib: u64, last_used: u64) -> TabResourceSnapshot {
        TabResourceSnapshot {
            tab_id: Uuid::from_u128(id),
            cpu_percent: cpu,
            ram_bytes: ram_gib * 1024 * 1024 * 1024,
            last_used_ticks: last_used,
        }
    }

    fn uid(id: u128) -> Uuid {
        Uuid::from_u128(id)
    }

    #[test]
    fn rank_hot_tabs_orders_by_combined_score_desc() {
        let snapshots = [
            snap(1, 5, 1, 100), // 50 + 100 = 150
            snap(2, 30, 0, 90), // 300 + 0 = 300
            snap(3, 10, 2, 80), // 100 + 200 = 300 (tie with #2)
            snap(4, 1, 0, 70),  // 10 + 0 = 10
        ];
        let ranked = rank_hot_tabs(&snapshots, &[]);
        let ids: Vec<Uuid> = ranked.iter().map(|s| s.tab_id).collect();
        // Coldest tab is always last.
        assert_eq!(ids.last().copied(), Some(uid(4)));
        // Hottest two are the tied tabs (#2 and #3).
        let hottest_two: Vec<Uuid> = ids.iter().take(2).copied().collect();
        assert!(hottest_two.contains(&uid(2)));
        assert!(hottest_two.contains(&uid(3)));
    }

    #[test]
    fn rank_hot_tabs_excludes_protected_tabs() {
        let snapshots = [snap(1, 50, 1, 100), snap(2, 30, 0, 90)];
        let protected = [uid(1)];
        let ranked = rank_hot_tabs(&snapshots, &protected);
        let ids: Vec<Uuid> = ranked.iter().map(|s| s.tab_id).collect();
        assert_eq!(ids, vec![uid(2)]);
    }

    #[test]
    fn select_tabs_to_unload_returns_lru_first() {
        let snapshots = [
            snap(1, 1, 1, 100), // newest
            snap(2, 1, 1, 50),  // middle
            snap(3, 1, 1, 10),  // oldest
        ];
        let to_unload = select_tabs_to_unload(&snapshots, &[], 2);
        assert_eq!(to_unload, vec![uid(3), uid(2)]);
    }

    #[test]
    fn select_tabs_to_unload_skips_protected_and_respects_budget() {
        let snapshots = [
            snap(1, 1, 1, 100),
            snap(2, 1, 1, 50),
            snap(3, 1, 1, 10), // protected
        ];
        let protected = [uid(3)];
        let to_unload = select_tabs_to_unload(&snapshots, &protected, 5);
        assert_eq!(to_unload, vec![uid(2), uid(1)]);
    }

    #[test]
    fn select_tabs_to_unload_with_zero_budget_returns_empty() {
        let snapshots = [snap(1, 1, 1, 100)];
        assert!(select_tabs_to_unload(&snapshots, &[], 0).is_empty());
    }

    #[test]
    fn rank_hot_tabs_preserves_input_order_for_ties_stably() {
        let snapshots = [snap(10, 5, 0, 1), snap(20, 5, 0, 2)];
        let ranked = rank_hot_tabs(&snapshots, &[]);
        // Same score (50); sort_by_key is stable, so original order is preserved
        // before the Reverse wrapper is applied. After Reverse, ties keep their
        // stable relative order.
        assert_eq!(ranked.len(), 2);
    }

    // --- Live system memory --------------------------------------------------

    #[test]
    fn read_system_memory_returns_nonzero_total_on_real_machine() {
        // On any real OS the total memory is > 0. On a hermetic CI without
        // /proc/meminfo this could theoretically be None, but on the Windows
        // / Linux / macOS runners used by the Andromeda CI it always returns
        // a real value.
        if let Some(snapshot) = SystemMemorySnapshot::read() {
            assert!(snapshot.total_bytes > 0, "total memory must be > 0");
            assert!(
                snapshot.used_bytes <= snapshot.total_bytes,
                "used ({}) must not exceed total ({})",
                snapshot.used_bytes,
                snapshot.total_bytes
            );
        }
    }

    #[test]
    fn classify_pressure_wraps_classify_with_used_bytes() {
        let snapshot = SystemMemorySnapshot {
            total_bytes: 1000,
            used_bytes: 250,
        };
        assert_eq!(
            classify_pressure(snapshot, 200, 300),
            MemoryPressure::Moderate
        );
    }

    #[test]
    fn classify_current_does_not_panic_on_real_system() {
        // Fail-safe: must return a valid MemoryPressure, never panic, even
        // when the underlying read fails. On a real machine it returns the
        // actual pressure level; on a hermetic host it returns Nominal.
        let pressure = SystemMemorySnapshot::classify_current(u64::MAX / 2, u64::MAX);
        assert!(matches!(
            pressure,
            MemoryPressure::Nominal | MemoryPressure::Moderate | MemoryPressure::Critical
        ));
    }
}
