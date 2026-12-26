//! The standard functions PMD rules call, and PMD's own Java functions.
mod functions;
mod regexes;
mod signatures;
mod types;

pub use signatures::CallFacts;

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Time spent finding types and calls for the rules, over all threads.
pub static TYPE_NANOS: AtomicU64 = AtomicU64::new(0);
thread_local! {
    static TYPING: Cell<u32> = const { Cell::new(0) };
}

/// Runs a search for a type or a call and adds its time to `TYPE_NANOS`, once when searches run inside each other.
fn timed<T>(search: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let depth = TYPING.with(|depth| depth.replace(depth.get() + 1));
    let found = search();
    TYPING.with(|at| at.set(depth));
    if depth == 0 {
        TYPE_NANOS.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
    found
}
