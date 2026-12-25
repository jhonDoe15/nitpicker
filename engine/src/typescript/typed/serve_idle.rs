//! Lets the idle compiler go of the last project it held once no call has come for a while. It keeps the
//! latest snapshot between calls so the next call finds the files both programs share parsed; at the end of a package
//! or of the run that is only memory held for nothing.
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// How long no call may be running or waiting before the project is let go, unless `--debug typed-idle-release=<ms>`
/// says otherwise; 0 keeps the project, and a value that is no number leaves this wait.
const GRACE: Duration = Duration::from_millis(2000);

const NO_DEADLINE: Duration = Duration::from_secs(3600);

pub(super) fn grace() -> Option<Duration> {
    let given = crate::engine::settings::debug_value("typed-idle-release").and_then(|text| text.parse::<u64>().ok());
    Some(given.map_or(GRACE, Duration::from_millis)).filter(|grace| !grace.is_zero())
}

#[derive(Default)]
struct State {
    running: usize,
    quiet_since: Option<Instant>,
    last_left: Option<Instant>,
    ended: bool,
}

/// How many calls run or wait, and when the last one left.
#[derive(Default)]
pub(super) struct Quiet {
    state: Mutex<State>,
    changed: Condvar,
}

/// One call that runs or waits; the compiler counts as idle once none is left.
pub(super) struct Call<'a>(&'a Quiet);

/// Stops the watch when dropped.
pub(super) struct Watching<'a>(&'a Quiet);

impl Quiet {
    pub(super) fn begin(&self) -> Call<'_> {
        if let Ok(mut state) = self.state.lock() {
            if let Some(since) = state
                .last_left
                .take()
                .filter(|_| crate::engine::settings::debugging("trace"))
            {
                eprintln!(
                    "typed server: a call came after {} ms without one",
                    since.elapsed().as_millis()
                );
            }
            state.running += 1;
            state.quiet_since = None;
        }
        self.changed.notify_all();
        Call(self)
    }

    pub(super) fn watching(&self) -> Watching<'_> {
        if let Ok(mut state) = self.state.lock() {
            state.ended = false;
        }
        Watching(self)
    }

    /// Calls `release` once each time no call has run or waited for `grace`, until the watch ends.
    pub(super) fn watch(&self, grace: Duration, release: impl Fn()) {
        let Ok(mut state) = self.state.lock() else { return };
        while !state.ended {
            let quiet_for = state
                .quiet_since
                .filter(|_| state.running == 0)
                .map(|since| since.elapsed());
            let wait = match quiet_for {
                Some(quiet) if quiet >= grace => {
                    state.quiet_since = None;
                    drop(state);
                    release();
                    let Ok(again) = self.state.lock() else { return };
                    state = again;
                    continue;
                }
                Some(quiet) => grace.saturating_sub(quiet),
                None => NO_DEADLINE,
            };
            let Ok((again, _)) = self.changed.wait_timeout(state, wait) else {
                return;
            };
            state = again;
        }
    }
}

impl Drop for Call<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.0.state.lock() {
            state.running = state.running.saturating_sub(1);
            if state.running == 0 {
                state.quiet_since = Some(Instant::now());
                state.last_left = state.quiet_since;
            }
        }
        self.0.changed.notify_all();
    }
}

impl Drop for Watching<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.0.state.lock() {
            state.ended = true;
        }
        self.0.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};

    const SOON: Duration = Duration::from_millis(10);
    const LONG: Duration = Duration::from_secs(10);
    const LONG_ENOUGH_TO_SEE_NONE: Duration = Duration::from_millis(250);

    fn with_watch<T>(quiet: &Quiet, grace: Duration, body: impl FnOnce(&Receiver<()>) -> T) -> T {
        let (sender, released) = channel();
        std::thread::scope(|scope| {
            let watching = quiet.watching();
            scope.spawn(move || quiet.watch(grace, || sender.send(()).unwrap_or_default()));
            let result = body(&released);
            drop(watching);
            result
        })
    }

    #[test]
    fn releases_after_the_last_call_has_been_gone_for_the_grace() {
        let quiet = Quiet::default();
        drop(quiet.begin());
        with_watch(&quiet, SOON, |released| assert!(released.recv_timeout(LONG).is_ok()));
    }

    #[test]
    fn releases_again_after_each_later_call() {
        let quiet = Quiet::default();
        drop(quiet.begin());
        with_watch(&quiet, SOON, |released| {
            assert!(released.recv_timeout(LONG).is_ok());
            drop(quiet.begin());
            assert!(released.recv_timeout(LONG).is_ok());
        });
    }

    #[test]
    fn does_not_release_before_a_call_or_while_one_runs() {
        let quiet = Quiet::default();
        with_watch(&quiet, SOON, |released| {
            assert!(released.recv_timeout(LONG_ENOUGH_TO_SEE_NONE).is_err());
        });
        let running = quiet.begin();
        with_watch(&quiet, SOON, |released| {
            assert!(released.recv_timeout(LONG_ENOUGH_TO_SEE_NONE).is_err());
        });
        drop(running);
    }

    #[test]
    fn a_call_that_waits_keeps_the_project_until_it_leaves() {
        let quiet = Quiet::default();
        drop(quiet.begin());
        let waiting = quiet.begin();
        with_watch(&quiet, SOON, |released| {
            assert!(released.recv_timeout(LONG_ENOUGH_TO_SEE_NONE).is_err());
            drop(waiting);
            assert!(released.recv_timeout(LONG).is_ok());
        });
    }
}
