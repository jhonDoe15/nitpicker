//! How a command stops early with an exit status (a usage error, or work handed back to the tool it replaces). A
//! command of its own exits there. Inside `java-module`, each family runs in `family`: a stop ends that family alone
//! and becomes its hand-back, and the other families' results stand. Once a family has run, a stop outside one
//! unwinds to `main`, which exits with its status.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

static CONTAINED: AtomicBool = AtomicBool::new(false);

/// The payload of a stop inside `family`; the panic hook stays quiet about it.
pub struct Stop {
    pub status: i32,
    pub line: String,
}

/// The exit status of a panic that is no stop, as the process gives it when the work thread panics.
pub const PANICKED: i32 = 101;

/// Prints `line` on stderr, then exits with `status`, or, inside `family`, ends that family.
pub fn stop(status: i32, line: &str) -> ! {
    eprintln!("{line}");
    if CONTAINED.load(Ordering::Relaxed) {
        std::panic::panic_any(Stop {
            status,
            line: line.to_string(),
        });
    }
    std::process::exit(status)
}

/// From now on a stop unwinds instead of exiting, also outside `family`: a build session answers it for the unit.
pub fn contain() {
    CONTAINED.store(true, Ordering::Relaxed);
}

/// Runs one family of a module request: a stop in `work` comes back as the exit status and the text its own command
/// would have stopped with, a panic as status `PANICKED` and the panic's message.
pub fn family<R>(work: impl FnOnce() -> R) -> Result<R, Stop> {
    CONTAINED.store(true, Ordering::Relaxed);
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| match payload.downcast::<Stop>() {
        Ok(stop) => *stop,
        Err(payload) => Stop {
            status: PANICKED,
            line: super::guard::reason(payload.as_ref()),
        },
    })
}

/// Whether a panic's payload is a stop, which a pass over one file passes on instead of keeping.
pub fn is_stop(payload: &(dyn std::any::Any + Send)) -> bool {
    payload.is::<Stop>()
}
