#![forbid(unsafe_code)]
//! Ressourcenverwaltung: Tab-Sleeping (Chrome Memory Saver) und
//! RAM-/CPU-Limits (Opera GX GX Control).
//!
//! Die Crate trifft nur Entscheidungen. Das tatsächliche Einfrieren von Tabs
//! übernimmt der Browser-Host.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabResource {
    pub id: Uuid,
    pub memory_mb: u64,
    /// Sekunden seit der letzten Nutzung des Tabs.
    pub idle_secs: u64,
    pub is_active: bool,
    pub is_pinned: bool,
    pub is_audible: bool,
    pub is_sleeping: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcePolicy {
    /// Tabs nach dieser Leerlaufzeit schlafen legen. `None` = nie.
    pub sleep_after_secs: Option<u64>,
    /// Obergrenze für den Gesamtspeicher aller wachen Tabs.
    pub memory_limit_mb: Option<u64>,
    /// CPU-Anteil, den Hintergrund-Tabs insgesamt nutzen dürfen (1–100).
    pub cpu_limit_percent: Option<u8>,
}

impl Default for ResourcePolicy {
    fn default() -> Self {
        Self {
            sleep_after_secs: Some(30 * 60),
            memory_limit_mb: None,
            cpu_limit_percent: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SleepReason {
    Idle,
    MemoryPressure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SleepAction {
    pub tab_id: Uuid,
    pub reason: SleepReason,
}

impl TabResource {
    /// Aktive, angeheftete, hörbare und bereits schlafende Tabs bleiben unberührt.
    fn can_sleep(&self) -> bool {
        !self.is_active && !self.is_pinned && !self.is_audible && !self.is_sleeping
    }
}

/// Berechnet, welche Tabs schlafen gelegt werden sollen.
pub fn plan(policy: &ResourcePolicy, tabs: &[TabResource]) -> Vec<SleepAction> {
    let mut actions: Vec<SleepAction> = Vec::new();

    if let Some(limit) = policy.sleep_after_secs {
        for tab in tabs {
            if tab.can_sleep() && tab.idle_secs >= limit {
                actions.push(SleepAction {
                    tab_id: tab.id,
                    reason: SleepReason::Idle,
                });
            }
        }
    }

    if let Some(limit_mb) = policy.memory_limit_mb {
        let already_planned =
            |id: Uuid, actions: &[SleepAction]| actions.iter().any(|action| action.tab_id == id);

        let mut awake_total: u64 = tabs
            .iter()
            .filter(|tab| !tab.is_sleeping && !already_planned(tab.id, &actions))
            .map(|tab| tab.memory_mb)
            .sum();

        if awake_total > limit_mb {
            let mut candidates: Vec<&TabResource> = tabs
                .iter()
                .filter(|tab| tab.can_sleep() && !already_planned(tab.id, &actions))
                .collect();

            // Größte Speicherverbraucher zuerst, bei Gleichstand der am längsten ungenutzte.
            candidates.sort_by(|a, b| {
                b.memory_mb
                    .cmp(&a.memory_mb)
                    .then(b.idle_secs.cmp(&a.idle_secs))
            });

            for tab in candidates {
                if awake_total <= limit_mb {
                    break;
                }
                awake_total = awake_total.saturating_sub(tab.memory_mb);
                actions.push(SleepAction {
                    tab_id: tab.id,
                    reason: SleepReason::MemoryPressure,
                });
            }
        }
    }

    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(memory_mb: u64, idle_secs: u64) -> TabResource {
        TabResource {
            id: Uuid::new_v4(),
            memory_mb,
            idle_secs,
            is_active: false,
            is_pinned: false,
            is_audible: false,
            is_sleeping: false,
        }
    }

    #[test]
    fn idle_tabs_are_put_to_sleep() {
        let policy = ResourcePolicy {
            sleep_after_secs: Some(60),
            ..ResourcePolicy::default()
        };
        let idle = tab(100, 120);
        let fresh = tab(100, 10);

        let actions = plan(&policy, &[idle.clone(), fresh]);

        assert_eq!(
            actions,
            vec![SleepAction {
                tab_id: idle.id,
                reason: SleepReason::Idle
            }]
        );
    }

    #[test]
    fn protected_tabs_never_sleep() {
        let policy = ResourcePolicy {
            sleep_after_secs: Some(1),
            memory_limit_mb: Some(1),
            cpu_limit_percent: None,
        };
        let mut active = tab(500, 999);
        active.is_active = true;
        let mut pinned = tab(500, 999);
        pinned.is_pinned = true;
        let mut audible = tab(500, 999);
        audible.is_audible = true;
        let mut sleeping = tab(500, 999);
        sleeping.is_sleeping = true;

        assert!(plan(&policy, &[active, pinned, audible, sleeping]).is_empty());
    }

    #[test]
    fn memory_limit_sleeps_largest_tabs_first_until_under_limit() {
        let policy = ResourcePolicy {
            sleep_after_secs: None,
            memory_limit_mb: Some(1000),
            cpu_limit_percent: None,
        };
        let mut active = tab(600, 0);
        active.is_active = true;
        let big = tab(700, 5);
        let small = tab(200, 5);

        let actions = plan(&policy, &[active, small, big.clone()]);

        // 1500 MB wach, Limit 1000: Das große Tab (700) reicht, das kleine bleibt.
        assert_eq!(
            actions,
            vec![SleepAction {
                tab_id: big.id,
                reason: SleepReason::MemoryPressure
            }]
        );
    }

    #[test]
    fn idle_sleep_counts_towards_memory_budget() {
        let policy = ResourcePolicy {
            sleep_after_secs: Some(60),
            memory_limit_mb: Some(500),
            cpu_limit_percent: None,
        };
        let mut active = tab(400, 0);
        active.is_active = true;
        let idle = tab(300, 600);
        let other = tab(300, 5);

        let actions = plan(&policy, &[active, idle.clone(), other]);

        // Nach dem Idle-Sleep sind 700 MB wach, Limit 500 → zusätzlich das andere Tab.
        assert_eq!(actions.len(), 2);
        assert_eq!(
            actions[0],
            SleepAction {
                tab_id: idle.id,
                reason: SleepReason::Idle
            }
        );
        assert_eq!(actions[1].reason, SleepReason::MemoryPressure);
    }

    #[test]
    fn no_limits_means_no_actions() {
        let policy = ResourcePolicy {
            sleep_after_secs: None,
            memory_limit_mb: None,
            cpu_limit_percent: None,
        };

        assert!(plan(&policy, &[tab(9999, 99999)]).is_empty());
    }
}
