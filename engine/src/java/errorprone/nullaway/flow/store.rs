//! What is known about each access path, and how two such stores join.
use super::super::{ABSENT, BOTTOM, NULLABLE};

pub type Store = Vec<u8>;

pub fn least_upper(a: u8, b: u8) -> u8 {
    if a == b || b == BOTTOM {
        a
    } else if a == BOTTOM {
        b
    } else {
        NULLABLE
    }
}

pub fn greatest_lower(a: u8, b: u8) -> u8 {
    if a == b || b == NULLABLE {
        a
    } else if a == NULLABLE {
        b
    } else {
        BOTTOM
    }
}

pub fn read(store: &Store, path: usize) -> u8 {
    store.get(path).copied().unwrap_or(ABSENT)
}

pub fn write(store: &mut Store, path: usize, value: u8) {
    if store.len() <= path {
        store.resize(path + 1, ABSENT);
    }
    store[path] = value;
}

/// Keeps what both sides know. Says whether the target changed.
pub fn join(target: &mut Option<Store>, from: &Store) -> bool {
    let Some(known) = target else {
        *target = Some(from.clone());
        return true;
    };
    let mut changed = false;
    for (path, slot) in known.iter_mut().enumerate() {
        let other = read(from, path);
        let joined = if *slot == ABSENT || other == ABSENT {
            ABSENT
        } else {
            least_upper(*slot, other)
        };
        if joined != *slot {
            *slot = joined;
            changed = true;
        }
    }
    changed
}
