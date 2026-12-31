//! SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA: a static field written while the lock taken last is one of an
//! instance: a `synchronized` instance method, or a block on anything but a class or a static field. SpotBugs reads
//! the code top to bottom, so it takes the lock as given back after the first `return` inside the block, and after a
//! block inside the block. Priority 2.
use super::super::place;
use super::events::{Event, Lock};
use super::{Best, Code};

pub const PATTERN: &str = "SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA";

pub fn check(code: &Code) {
    let around = code.declares("synchronized") && !code.is_static();
    let given = around.then_some(Lock::Instance);
    let mut held = given;
    let mut best = Best::default();
    for event in &code.events {
        match event {
            Event::Enter(lock) => held = Some(*lock),
            Event::Leave => held = given,
            Event::Write(field, at, _) if held == Some(Lock::Instance) => best.add(field, 2, *at),
            _ => {}
        }
    }
    for (priority, at, field) in best.0.into_values() {
        let lock = if around {
            "synchronized method"
        } else {
            "synchronization lock"
        };
        let message = format!(
            "Static field \"{}\" is modified by an instance level {lock}.",
            field.name
        );
        code.report(
            PATTERN,
            at,
            &field,
            place::function(&code.method.label),
            (priority, message),
        );
    }
}
