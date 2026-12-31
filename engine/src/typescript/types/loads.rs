//! Keeps the programs of a shared session loaded while another one loads. A load takes a config that others extend
//! from the session with all the configs above it, but owns only that one until it is done: if the last program that
//! owns one above goes meanwhile, the compiler cannot find it and the load fails.
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// How many released programs stay before further loads wait until they are gone.
const KEPT: usize = 2;

#[derive(Default)]
struct State {
    running: usize,
    late: Vec<Vec<u8>>,
}

#[derive(Default)]
pub(super) struct Loads {
    state: Mutex<State>,
    emptied: Condvar,
}

impl Loads {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs a load; the last one that runs then lets go of what was released meanwhile.
    pub(super) fn load<T>(&self, work: impl FnOnce() -> T, let_go: impl Fn(&[u8])) -> T {
        let mut state = self
            .emptied
            .wait_while(self.state(), |state| state.late.len() >= KEPT)
            .unwrap_or_else(PoisonError::into_inner);
        state.running += 1;
        drop(state);
        let loaded = work();
        let mut state = self.state();
        state.running -= 1;
        if state.running == 0 {
            for late in std::mem::take(&mut state.late) {
                let_go(&late);
            }
            self.emptied.notify_all();
        }
        loaded
    }

    /// Releases a snapshot now, with no load starting meanwhile, or leaves it to the last load that runs: `None`.
    pub(super) fn release<T>(&self, snapshot: &[u8], work: impl FnOnce() -> T) -> Option<T> {
        let mut state = self.state();
        if state.running == 0 {
            return Some(work());
        }
        state.late.push(snapshot.to_vec());
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_release_waits_for_the_last_load_that_runs() {
        let loads = Loads::default();
        let gone = RefCell::new(Vec::new());
        let let_go = |late: &[u8]| gone.borrow_mut().push(late.to_vec());
        let loaded = loads.load(
            || {
                loads.load(|| assert_eq!(loads.release(b"first", || ()), None), let_go);
                assert!(gone.borrow().is_empty(), "another load still runs");
                7
            },
            let_go,
        );
        assert_eq!(loaded, 7);
        assert_eq!(gone.borrow().as_slice(), [b"first".to_vec()]);
        assert_eq!(loads.release(b"third", || 3), Some(3));
        loads.load(|| (), let_go);
        assert_eq!(gone.borrow().len(), 1, "each goes once");
    }

    #[test]
    fn a_load_waits_when_too_many_released_programs_stay() {
        let loads = Loads::default();
        let gone = Mutex::new(0);
        let let_go = |_: &[u8]| *gone.lock().unwrap() += 1;
        std::thread::scope(|scope| {
            loads.load(
                || {
                    (0..KEPT).for_each(|_| assert_eq!(loads.release(b"late", || ()), None));
                    let next = scope.spawn(|| loads.load(|| assert_eq!(*gone.lock().unwrap(), KEPT), let_go));
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    assert!(!next.is_finished());
                },
                let_go,
            );
        });
    }
}
