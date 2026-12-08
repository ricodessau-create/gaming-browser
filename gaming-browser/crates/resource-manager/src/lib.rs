use serde::{Deserialize, Serialize};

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
    fn is_protected(self) -> bool {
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
}
