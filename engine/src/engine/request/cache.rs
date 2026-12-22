//! Thread caches that outlive one file but not one request: each keeps the values of the last few requests it was
//! filled for, by number, so requests whose files interleave on the same threads (the lenses of one module request)
//! do not empty each other's.
use std::cell::{RefCell, RefMut};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

static NUMBERED: AtomicU64 = AtomicU64::new(0);

/// How many requests a thread cache keeps at least; the one used longest ago goes first.
pub const KEPT: usize = 8;

static KEEPING: AtomicUsize = AtomicUsize::new(KEPT);

/// Keeps at least `requests` requests in every thread cache from now on: as many as interleave on the threads.
pub fn keep_at_least(requests: usize) {
    KEEPING.fetch_max(requests, Ordering::Relaxed);
}

/// A number no other request, project or rule set of the process has.
pub fn next_number() -> u64 {
    NUMBERED.fetch_add(1, Ordering::Relaxed)
}

/// The values of a thread cache, by request number, used last at the end.
pub struct Kept<T>(Vec<(u64, T)>);

impl<T> Kept<T> {
    pub const fn new() -> Kept<T> {
        Kept(Vec::new())
    }
}

/// The cache of `slot` for the request numbered `number`, started empty when the slot holds none for it.
pub fn for_request<T: Default>(slot: &RefCell<Kept<T>>, number: u64) -> RefMut<'_, T> {
    let mut held = slot.borrow_mut();
    match held.0.iter().position(|(known, _)| *known == number) {
        Some(at) => {
            let entry = held.0.remove(at);
            held.0.push(entry);
        }
        None => {
            if held.0.len() >= KEEPING.load(Ordering::Relaxed) {
                held.0.remove(0);
            }
            held.0.push((number, T::default()));
        }
    }
    RefMut::map(held, |kept| &mut kept.0.last_mut().expect("just pushed").1)
}
