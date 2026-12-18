//! The snapshots that calls on one shared compiler still use. A call builds its first snapshot from the latest one, so
//! the files both programs hold are parsed once; a snapshot is released once no call uses it and a newer one is the
//! latest. The compiler holds a snapshot once for each time an update named it, and is told as often to release it.
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
struct Held {
    users: usize,
    owed: usize,
    project: Option<String>,
    seen: usize,
}

#[derive(Default)]
struct Ledger {
    latest: Option<u64>,
    held: HashMap<u64, Held>,
}

impl Ledger {
    fn leave(&mut self, snapshot: u64, released: &mut Vec<u64>) {
        let Some(held) = self.held.get_mut(&snapshot) else { return };
        held.users = held.users.saturating_sub(1);
        if held.users == 0 {
            let owed = held.owed;
            self.held.remove(&snapshot);
            released.extend(std::iter::repeat_n(snapshot, owed));
        }
    }
}

#[derive(Default)]
pub struct Snapshots {
    ledger: Mutex<Ledger>,
}

impl Snapshots {
    /// The latest snapshot, the project open in it and how many file changes it holds, now used by one more call.
    pub fn join(&self) -> Option<(u64, Option<String>, usize)> {
        let mut ledger = self.ledger.lock().ok()?;
        let latest = ledger.latest?;
        let held = ledger.held.get_mut(&latest)?;
        held.users += 1;
        Some((latest, held.project.clone(), held.seen))
    }

    /// A snapshot an update answered with, used by the call that asked and now the latest. The call stops using the
    /// one it built it from. Gives back the snapshots to release.
    pub fn adopt(&self, snapshot: u64, (project, seen): (Option<String>, usize), from: u64) -> Vec<u64> {
        let mut released = Vec::new();
        let Ok(mut ledger) = self.ledger.lock() else { return released };
        let held = ledger.held.entry(snapshot).or_default();
        held.owed += 1;
        held.users += 1;
        held.project = project;
        held.seen = seen;
        if ledger.latest != Some(snapshot) {
            ledger.held.entry(snapshot).or_default().users += 1;
            if let Some(before) = ledger.latest.replace(snapshot) {
                ledger.leave(before, &mut released);
            }
        }
        if from != 0 {
            ledger.leave(from, &mut released);
        }
        released
    }

    /// A call no longer uses its snapshot. Gives back the snapshots to release.
    pub fn leave(&self, snapshot: u64) -> Vec<u64> {
        let mut released = Vec::new();
        if let Ok(mut ledger) = self.ledger.lock() {
            ledger.leave(snapshot, &mut released);
        }
        released
    }
}

#[cfg(test)]
mod tests {
    use super::Snapshots;

    #[test]
    fn keeps_the_latest_snapshot_and_releases_older_ones_once_unused() {
        let snapshots = Snapshots::default();
        assert_eq!(snapshots.join(), None);
        assert!(snapshots.adopt(1, (Some("a".into()), 0), 0).is_empty());
        assert!(snapshots.leave(1).is_empty());
        assert_eq!(snapshots.join(), Some((1, Some("a".into()), 0)));
        assert_eq!(snapshots.join(), Some((1, Some("a".into()), 0)));
        assert!(snapshots.adopt(2, (Some("b".into()), 4), 1).is_empty());
        assert_eq!(snapshots.adopt(3, (Some("c".into()), 5), 1), [1]);
        assert_eq!(snapshots.leave(2), [2]);
        assert_eq!(snapshots.join(), Some((3, Some("c".into()), 5)));
    }

    #[test]
    fn releases_a_snapshot_as_often_as_updates_named_it() {
        let snapshots = Snapshots::default();
        snapshots.adopt(1, (None, 0), 0);
        assert!(snapshots.adopt(1, (None, 0), 1).is_empty());
        assert_eq!(snapshots.adopt(2, (None, 0), 1), [1, 1]);
        assert_eq!(snapshots.leave(2), Vec::<u64>::new());
        let joined = snapshots.join().unwrap().0;
        assert_eq!(snapshots.adopt(4, (None, 0), joined), [2]);
    }
}
