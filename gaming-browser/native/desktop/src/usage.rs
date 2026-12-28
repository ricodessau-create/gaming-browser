//! Verbrauch je Tab für den Hot-Tabs-Killer (Messung nur unter Windows).
#![cfg_attr(not(windows), allow(dead_code))]

use std::collections::HashMap;
use std::time::Instant;

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub heap_mb: u32,
    pub cpu_percent: u8,
}

/// Merkt sich die letzte Messung je Tab, um aus der summierten Rechenzeit Prozent zu machen.
#[derive(Default)]
pub struct Meter {
    last: HashMap<String, (f64, Instant)>,
    pub current: HashMap<String, Usage>,
}

impl Meter {
    /// Trägt die Antwort von `Performance.getMetrics` ein.
    pub fn record(&mut self, id: &str, json: &str, now: Instant) {
        let Some((heap, seconds)) = parse(json) else {
            return;
        };
        let cpu = match self.last.insert(id.to_string(), (seconds, now)) {
            Some((before, then)) => {
                let elapsed = now.duration_since(then).as_secs_f64();
                if elapsed > 0.0 {
                    ((seconds - before) / elapsed * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                }
            }
            None => 0.0,
        };
        self.current.insert(
            id.to_string(),
            Usage {
                heap_mb: (heap / 1_048_576.0).round() as u32,
                cpu_percent: cpu.round() as u8,
            },
        );
    }

    /// Vergisst Tabs, die keine Webseite mehr geladen haben.
    pub fn retain(&mut self, live: impl Fn(&str) -> bool) {
        self.last.retain(|id, _| live(id));
        self.current.retain(|id, _| live(id));
    }
}

/// (JavaScript-Speicher in Byte, bisherige Rechenzeit in Sekunden)
fn parse(json: &str) -> Option<(f64, f64)> {
    let value: Value = serde_json::from_str(json).ok()?;
    let metrics = value.get("metrics")?.as_array()?;
    let find = |name: &str| {
        metrics
            .iter()
            .find(|metric| metric.get("name").and_then(Value::as_str) == Some(name))?
            .get("value")?
            .as_f64()
    };
    Some((find("JSHeapUsedSize")?, find("TaskDuration")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn reply(heap: u64, seconds: f64) -> String {
        format!(
            r#"{{"metrics":[{{"name":"TaskDuration","value":{seconds}}},{{"name":"JSHeapUsedSize","value":{heap}}}]}}"#
        )
    }

    #[test]
    fn turns_task_time_into_percent_and_forgets_closed_tabs() {
        let mut meter = Meter::default();
        let start = Instant::now();
        meter.record("a", &reply(10 * 1_048_576, 1.0), start);
        meter.record(
            "a",
            &reply(20 * 1_048_576, 2.0),
            start + Duration::from_secs(4),
        );
        assert_eq!(
            meter.current["a"],
            Usage {
                heap_mb: 20,
                cpu_percent: 25
            }
        );
        meter.record("a", "kaputt", start + Duration::from_secs(5));
        assert_eq!(meter.current["a"].heap_mb, 20);
        meter.retain(|_| false);
        assert!(meter.current.is_empty());
    }
}
