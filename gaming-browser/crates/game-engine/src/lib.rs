use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameProcess {
    pub process_name: String,
    pub process_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameProfile {
    pub id: String,
    pub display_name: String,
    /// Executable names are compared case-insensitively without a path.
    pub executables: Vec<String>,
}

impl GameProfile {
    pub fn matches(&self, process: &GameProcess) -> bool {
        let candidate = process
            .process_name
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(&process.process_name);
        self.executables
            .iter()
            .any(|name| name.eq_ignore_ascii_case(candidate))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GameDetectionState {
    pub matched_profile_id: Option<String>,
    pub matched_process_id: Option<u32>,
}

pub fn detect_game(processes: &[GameProcess], profiles: &[GameProfile]) -> GameDetectionState {
    for profile in profiles {
        if let Some(process) = processes.iter().find(|process| profile.matches(process)) {
            return GameDetectionState {
                matched_profile_id: Some(profile.id.clone()),
                matched_process_id: Some(process.process_id),
            };
        }
    }
    GameDetectionState::default()
}

// === Built-in catalog of well-known games =====================================
//
// Returns a curated catalog of well-known game executables used for automatic
// game detection. The list is intentionally small and focused on games commonly
// played while a browser is open. Users can add their own profiles via
// configuration; this catalog is just the default seed.

pub fn known_games() -> Vec<GameProfile> {
    vec![
        GameProfile {
            id: "counter-strike-2".into(),
            display_name: "Counter-Strike 2".into(),
            executables: vec!["cs2.exe".into(), "csgo.exe".into()],
        },
        GameProfile {
            id: "dota-2".into(),
            display_name: "Dota 2".into(),
            executables: vec!["dota2.exe".into()],
        },
        GameProfile {
            id: "valorant".into(),
            display_name: "Valorant".into(),
            executables: vec![
                "valorant.exe".into(),
                "VALORANT-Win64-Shipping.exe".into(),
            ],
        },
        GameProfile {
            id: "league-of-legends".into(),
            display_name: "League of Legends".into(),
            executables: vec![
                "League of Legends.exe".into(),
                "LeagueClient.exe".into(),
            ],
        },
        GameProfile {
            id: "fortnite".into(),
            display_name: "Fortnite".into(),
            executables: vec![
                "FortniteClient-Win64-Shipping.exe".into(),
                "FortniteLauncher.exe".into(),
            ],
        },
        GameProfile {
            id: "apex-legends".into(),
            display_name: "Apex Legends".into(),
            executables: vec!["r5apex.exe".into()],
        },
        GameProfile {
            id: "overwatch-2".into(),
            display_name: "Overwatch 2".into(),
            executables: vec!["Overwatch.exe".into()],
        },
        GameProfile {
            id: "cyberpunk-2077".into(),
            display_name: "Cyberpunk 2077".into(),
            executables: vec!["Cyberpunk2077.exe".into()],
        },
        GameProfile {
            id: "elden-ring".into(),
            display_name: "Elden Ring".into(),
            executables: vec!["ELDENRING.exe".into()],
        },
        GameProfile {
            id: "minecraft-java".into(),
            display_name: "Minecraft (Java)".into(),
            // Best-effort: javaw.exe is shared by many Java apps; production
            // detection should combine this with a window-title check.
            executables: vec!["javaw.exe".into()],
        },
    ]
}

// === Auto Game-Mode decision ==================================================

/// User-controlled auto game-mode configuration. When `enabled` is true, the
/// host applies Game Mode automatically whenever a known game is detected.
/// The performance profile to use per game is configured elsewhere (in the
/// browser-core GamingConfig) so this crate stays standalone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoGameModeConfig {
    pub enabled: bool,
}

impl Default for AutoGameModeConfig {
    fn default() -> Self {
        Self { enabled: false }
    }
}

/// Decision returned to the host: should Game Mode be turned on, and which
/// game triggered it? The host looks up the per-game profile in its own
/// config and applies the matching resource-manager policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AutoGameModeDecision {
    pub enable_game_mode: bool,
    pub matched_game_id: Option<String>,
}

/// Pure function: produce the auto game-mode decision from the current
/// detection state and configuration. The host is responsible for actually
/// applying it (this crate never starts/stops anything itself).
pub fn decide_auto_game_mode(
    detection: &GameDetectionState,
    config: &AutoGameModeConfig,
) -> AutoGameModeDecision {
    if !config.enabled {
        return AutoGameModeDecision::default();
    }
    match &detection.matched_profile_id {
        Some(game_id) => AutoGameModeDecision {
            enable_game_mode: true,
            matched_game_id: Some(game_id.clone()),
        },
        None => AutoGameModeDecision::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_executable_case_insensitively_and_ignores_path() {
        let profile = GameProfile {
            id: "sample".into(),
            display_name: "Sample Game".into(),
            executables: vec!["game.exe".into()],
        };
        let process = GameProcess {
            process_name: r"C:\\Games\\GAME.EXE".into(),
            process_id: 42,
        };
        assert!(profile.matches(&process));
    }

    #[test]
    fn matches_executable_from_windows_and_unix_paths() {
        let profile = GameProfile {
            id: "sample".into(),
            display_name: "Sample Game".into(),
            executables: vec!["game.exe".into()],
        };

        for process_name in [r"C:\\Games\\game.exe", "/opt/games/game.exe"] {
            let process = GameProcess {
                process_name: process_name.into(),
                process_id: 99,
            };
            assert!(profile.matches(&process), "failed to match {process_name}");
        }
    }

    #[test]
    fn does_not_match_a_similar_but_different_executable() {
        let profile = GameProfile {
            id: "sample".into(),
            display_name: "Sample Game".into(),
            executables: vec!["game.exe".into()],
        };
        let process = GameProcess {
            process_name: r"C:\\Games\\not-game.exe".into(),
            process_id: 100,
        };

        assert!(!profile.matches(&process));
    }

    #[test]
    fn detection_returns_no_match_for_unknown_process() {
        let state = detect_game(
            &[GameProcess {
                process_name: "browser.exe".into(),
                process_id: 7,
            }],
            &[],
        );
        assert_eq!(state, GameDetectionState::default());
    }

    // --- Catalog --------------------------------------------------------------

    #[test]
    fn known_games_catalog_is_non_empty_and_has_unique_ids() {
        let games = known_games();
        assert!(!games.is_empty());
        let mut ids: Vec<&str> = games.iter().map(|g| g.id.as_str()).collect();
        ids.sort();
        let initial_len = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), initial_len, "duplicate game ids in catalog");
    }

    #[test]
    fn known_catalog_detects_valorant_process() {
        let profiles = known_games();
        let processes = [GameProcess {
            process_name: r"C:\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe".into(),
            process_id: 1234,
        }];
        let state = detect_game(&processes, &profiles);
        assert_eq!(state.matched_profile_id.as_deref(), Some("valorant"));
        assert_eq!(state.matched_process_id, Some(1234));
    }

    #[test]
    fn known_catalog_detects_cs2_process_case_insensitively() {
        let profiles = known_games();
        let processes = [GameProcess {
            process_name: r"D:\steam\cs2\CS2.EXE".into(),
            process_id: 99,
        }];
        let state = detect_game(&processes, &profiles);
        assert_eq!(state.matched_profile_id.as_deref(), Some("counter-strike-2"));
    }

    // --- Auto game-mode decision ----------------------------------------------

    #[test]
    fn auto_mode_disabled_never_enables_game_mode() {
        let config = AutoGameModeConfig { enabled: false };
        let detection = GameDetectionState {
            matched_profile_id: Some("valorant".into()),
            matched_process_id: Some(1),
        };
        let decision = decide_auto_game_mode(&detection, &config);
        assert!(!decision.enable_game_mode);
        assert_eq!(decision.matched_game_id, None);
    }

    #[test]
    fn auto_mode_enabled_with_no_detection_does_nothing() {
        let config = AutoGameModeConfig { enabled: true };
        let decision = decide_auto_game_mode(&GameDetectionState::default(), &config);
        assert!(!decision.enable_game_mode);
        assert_eq!(decision.matched_game_id, None);
    }

    #[test]
    fn auto_mode_enabled_with_detection_returns_matched_game_id() {
        let config = AutoGameModeConfig { enabled: true };
        let detection = GameDetectionState {
            matched_profile_id: Some("valorant".into()),
            matched_process_id: Some(42),
        };
        let decision = decide_auto_game_mode(&detection, &config);
        assert!(decision.enable_game_mode);
        assert_eq!(decision.matched_game_id.as_deref(), Some("valorant"));
    }
}
