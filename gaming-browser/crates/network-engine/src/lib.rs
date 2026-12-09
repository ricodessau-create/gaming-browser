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
}
