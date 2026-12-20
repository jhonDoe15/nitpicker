//! The snapshots that calls on one shared compiler still use. A call builds its first snapshot from the latest one, so
//! the files both programs hold are parsed once; a snapshot is released once no call uses it and a newer one is the
//! latest. The compiler holds a snapshot once for each time an update named it, and is told as often to release it.
//! The latest one stays held after its last call, so the next call finds its files parsed; an idle release replaces it
//! with a snapshot that holds no project.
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
    fn adopt(&mut self, snapshot: u64, (project, seen): (Option<String>, usize), from: u64, released: &mut Vec<u64>) {
        let held = self.held.entry(snapshot).or_default();
        held.owed += 1;
        held.users += 1;
        held.project = project;
        held.seen = seen;
        if self.latest != Some(snapshot) {
            self.held.entry(snapshot).or_default().users += 1;
            if let Some(before) = self.latest.replace(snapshot) {
                self.leave(before, released);
            }
        }
        if from != 0 {
            self.leave(from, released);
        }
    }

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

    /// The latest snapshot, its open project and file changes, when it holds a project that no call uses, now used
    /// by one more call: the one that closes the project.
    pub fn join_idle(&self) -> Option<(u64, String, usize)> {
        let mut ledger = self.ledger.lock().ok()?;
        let latest = ledger.latest?;
        let held = ledger.held.get_mut(&latest).filter(|held| held.users == 1)?;
        let project = held.project.clone()?;
        held.users += 1;
        Some((latest, project, held.seen))
    }

    /// A snapshot an update answered with, used by the call that asked and now the latest. The call stops using the
    /// one it built it from. Gives back the snapshots to release.
    pub fn adopt(&self, snapshot: u64, (project, seen): (Option<String>, usize), from: u64) -> Vec<u64> {
        let mut released = Vec::new();
        if let Ok(mut ledger) = self.ledger.lock() {
            ledger.adopt(snapshot, (project, seen), from, &mut released);
        }
        released
    }

    /// The snapshot that closing an idle project answered with, adopted as the latest only when `from` is still the
    /// latest and no call joined it meanwhile; else a call has built on it and the new snapshot is of no use. Gives
    /// back the snapshots to release, and whether the new one was adopted.
    pub fn adopt_closed(&self, snapshot: u64, seen: usize, from: u64) -> (Vec<u64>, bool) {
        let mut released = Vec::new();
        let Ok(mut ledger) = self.ledger.lock() else { return (released, false) };
        let idle = ledger.latest == Some(from) && ledger.held.get(&from).is_some_and(|held| held.users == 2);
        if idle {
            ledger.adopt(snapshot, (None, seen), from, &mut released);
        } else {
            released.push(snapshot);
            ledger.leave(from, &mut released);
        }
        (released, idle)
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

    #[test]
    fn closes_an_idle_project_only_while_no_call_uses_it() {
        let snapshots = Snapshots::default();
        assert_eq!(snapshots.join_idle(), None);
        snapshots.adopt(1, (Some("a".into()), 3), 0);
        assert_eq!(snapshots.join_idle(), None);
        assert!(snapshots.leave(1).is_empty());
        assert_eq!(snapshots.join_idle(), Some((1, "a".into(), 3)));
        assert_eq!(snapshots.join_idle(), None);
        assert_eq!(snapshots.adopt_closed(2, 3, 1), (vec![1], true));
        assert_eq!(snapshots.join(), Some((2, None, 3)));
        assert!(snapshots.leave(2).is_empty());
        assert!(snapshots.leave(2).is_empty());
        assert_eq!(snapshots.join_idle(), None);
    }

    #[test]
    fn drops_the_closed_snapshot_when_a_call_joined_meanwhile() {
        let snapshots = Snapshots::default();
        snapshots.adopt(1, (Some("a".into()), 0), 0);
        snapshots.leave(1);
        let (closing, ..) = snapshots.join_idle().unwrap();
        assert_eq!(snapshots.join(), Some((1, Some("a".into()), 0)));
        assert_eq!(snapshots.adopt_closed(2, 0, closing), (vec![2], false));
        assert_eq!(snapshots.join(), Some((1, Some("a".into()), 0)));
        assert!(snapshots.adopt(3, (Some("b".into()), 1), 1).is_empty());
        assert_eq!(snapshots.leave(1), [1]);
        assert_eq!(snapshots.join(), Some((3, Some("b".into()), 1)));
    }

    #[test]
    fn does_not_close_when_a_newer_snapshot_took_over() {
        let snapshots = Snapshots::default();
        snapshots.adopt(1, (Some("a".into()), 0), 0);
        snapshots.leave(1);
        let (closing, ..) = snapshots.join_idle().unwrap();
        let building = snapshots.join().unwrap().0;
        assert!(snapshots.adopt(2, (Some("b".into()), 1), building).is_empty());
        assert_eq!(snapshots.adopt_closed(3, 0, closing), (vec![3, 1], false));
        assert_eq!(snapshots.join(), Some((2, Some("b".into()), 1)));
    }
}
