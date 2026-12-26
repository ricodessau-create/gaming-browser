//! Speicherverbrauch des Browsers samt seiner Webview-Prozesse.

/// MB, die dieser Prozess und alle Kindprozesse belegen. Unter Linux anteilig gezählt (PSS),
/// damit gemeinsam genutzter Speicher nicht mehrfach zählt. `None`, wenn nicht messbar.
pub fn used_mb() -> Option<u64> {
    // macOS startet die WebKit-Prozesse nicht als Kinder der App – dort gäbe es falsche Werte.
    if cfg!(target_os = "macos") {
        return None;
    }
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing()
            .with_memory()
            .without_tasks(),
    );
    let own = sysinfo::get_current_pid().ok()?;
    let bytes: u64 = system
        .processes()
        .keys()
        .filter(|pid| {
            let mut current = Some(**pid);
            // Begrenzt, falls die Elternkette durch wiederverwendete Kennungen im Kreis läuft.
            for _ in 0..16 {
                match current {
                    Some(id) if id == own => return true,
                    Some(id) => current = system.process(id).and_then(|p| p.parent()),
                    None => break,
                }
            }
            false
        })
        .map(|pid| {
            proportional_bytes(pid.as_u32())
                .unwrap_or_else(|| system.process(*pid).map_or(0, |p| p.memory()))
        })
        .sum();
    (bytes > 0).then_some(bytes / (1024 * 1024))
}

fn proportional_bytes(pid: u32) -> Option<u64> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let text = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    let line = text.lines().find(|line| line.starts_with("Pss:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib * 1024)
}

#[cfg(test)]
mod tests {
    #[test]
    fn own_process_is_counted() {
        if !cfg!(target_os = "macos") {
            assert!(super::used_mb().is_some());
        }
    }
}
