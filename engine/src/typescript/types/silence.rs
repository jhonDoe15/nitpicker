//! Stops a compiler that sends nothing while a question waits. Reading its pipe blocks for as long as it takes, so a
//! thread of its own watches the time since the last answer and ends the process, which ends the read.
use std::process::Child;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const LIMIT: Duration = Duration::from_secs(600);
const CHECKS_PER_LIMIT: u32 = 20;

#[derive(Default)]
struct State {
    heard: Option<Instant>,
    stopped: bool,
}

pub struct Watch {
    state: Arc<Mutex<State>>,
    limit: Duration,
    _watching: Sender<()>,
}

impl Watch {
    pub fn over(child: Arc<Mutex<Child>>, limit: Duration) -> Watch {
        let state = Arc::new(Mutex::new(State::default()));
        let watched = Arc::clone(&state);
        let (watching, ended) = channel::<()>();
        std::thread::spawn(move || {
            while ended.recv_timeout(limit / CHECKS_PER_LIMIT) == Err(RecvTimeoutError::Timeout) {
                let Ok(mut state) = watched.lock() else { return };
                if state.heard.is_some_and(|heard| heard.elapsed() >= limit) {
                    state.stopped = true;
                    if let Ok(mut child) = child.lock() {
                        let _ = child.kill();
                    }
                    return;
                }
            }
        });
        Watch {
            state,
            limit,
            _watching: watching,
        }
    }

    /// A question was written, or an answer came while others still wait.
    pub fn heard(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.heard = Some(Instant::now());
        }
    }

    /// No question waits any more: the error of an exchange that failed because the compiler was stopped says why.
    pub fn done<T>(&self, outcome: std::io::Result<T>) -> std::io::Result<T> {
        let stopped = self.state.lock().map(|mut state| {
            state.heard = None;
            state.stopped
        });
        match outcome {
            Err(_) if stopped.unwrap_or(false) => Err(std::io::Error::other(format!(
                "the compiler has not answered for {} seconds",
                self.limit.as_secs_f64()
            ))),
            outcome => outcome,
        }
    }
}

#[cfg(all(test, unix))]
#[path = "silence_tests.rs"]
mod tests;
