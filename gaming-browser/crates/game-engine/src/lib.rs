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
}
