//! Thread caches that outlive one file but not one request: each holds the number of the request it was filled for
//! and starts empty again for another one.
use std::cell::{RefCell, RefMut};
use std::sync::atomic::{AtomicU64, Ordering};

static NUMBERED: AtomicU64 = AtomicU64::new(0);

/// A number no other request, project or rule set of the process has.
pub fn next_number() -> u64 {
    NUMBERED.fetch_add(1, Ordering::Relaxed)
}

/// The cache of `slot` for the request numbered `number`, emptied first when it was filled for another.
pub fn for_request<T: Default>(slot: &RefCell<(u64, T)>, number: u64) -> RefMut<'_, T> {
    let mut held = slot.borrow_mut();
    if held.0 != number {
        *held = (number, T::default());
    }
    RefMut::map(held, |(_, value)| value)
}
