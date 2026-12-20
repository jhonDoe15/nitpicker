//! The files calls on one shared compiler saw change, in the order they were seen. A snapshot holds what the log held
//! when it was made, so a call that builds on an older snapshot still tells the compiler about every change since,
//! even when another call saw the change first.
use std::sync::Mutex;

#[derive(Default)]
pub struct Changes {
    log: Mutex<Vec<String>>,
}

impl Changes {
    pub fn record(&self, paths: impl IntoIterator<Item = String>) {
        if let Ok(mut log) = self.log.lock() {
            log.extend(paths);
        }
    }

    /// The files that changed after the first `seen` entries, each once and sorted, and how many entries there are now.
    pub fn since(&self, seen: usize) -> (Vec<String>, usize) {
        let Ok(log) = self.log.lock() else { return (Vec::new(), seen) };
        let mut paths: Vec<String> = log.get(seen..).unwrap_or_default().to_vec();
        paths.sort();
        paths.dedup();
        (paths, log.len())
    }
}

#[cfg(test)]
mod tests {
    use super::Changes;

    #[test]
    fn hands_each_call_the_changes_after_its_snapshot() {
        let changes = Changes::default();
        changes.record(["b".to_string(), "a".to_string()]);
        changes.record(["b".to_string()]);
        assert_eq!(changes.since(0), (vec!["a".to_string(), "b".to_string()], 3));
        assert_eq!(changes.since(2), (vec!["b".to_string()], 3));
        assert_eq!(changes.since(3), (Vec::new(), 3));
    }
}
