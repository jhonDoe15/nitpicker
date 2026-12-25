//! What the run decides for each field from all its accesses (measured on SpotBugs 4.9.8 lab grids of up to 60
//! accesses, names chosen at random): with `lr`/`lw` the locked reads and writes and `ur`/`uw` the unlocked ones,
//! the field is reported (priority 2) when
//! - it is read and written outside construction (a field set only there is left alone),
//! - it is written without a lock (`uw > 0`), or some method that reads it without a lock reads or writes the heap
//!   twice or more (`heap.rs`); otherwise the priority is 3, below what a Java run shows,
//! - a method of its own class (lambdas included, nested classes not) holds the lock where it makes an access; a
//!   private method that counts as locked only because its callers hold the lock does not do,
//! - at least half of all accesses are locked (`lr + lw >= ur + uw`),
//! - and, when it is read without a lock, `5 * (lr + 2 * lw) >= 8 * (ur + 2 * uw) - 12`,
//! - unless the first eight accesses SpotBugs meets are all unlocked.
//!
//! It meets accesses class by class in its visiting order (`order.rs`), then as `units.rs` tells. The line is the one
//! of the first unlocked access it meets; the message gives the locked share of all accesses, rounded down.
use super::{Access, Declared, PATTERN};
use crate::engine::finding::Finding;
use std::collections::HashMap;
use std::sync::Mutex;

/// How many unlocked accesses in a row, met first, make SpotBugs give up on a field.
const UNLOCKED_START: usize = 8;

#[derive(Default)]
pub struct Sync {
    declared: Mutex<HashMap<(String, String), Declared>>,
    accesses: Mutex<Vec<Access>>,
}

impl Sync {
    pub fn note(&self, declared: Vec<((String, String), Declared)>, accesses: Vec<Access>) {
        self.declared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(declared);
        self.accesses
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(accesses);
    }

    pub fn settle(&self, visits: &super::super::order::Visits, out: &mut Vec<Finding>) {
        let declared = std::mem::take(&mut *self.declared.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let accesses = std::mem::take(&mut *self.accesses.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let mut fields: HashMap<(String, String), Vec<Access>> = HashMap::new();
        for access in accesses {
            if declared.get(&access.key).is_some_and(|field| !field.quiet) {
                fields.entry(access.key.clone()).or_default().push(access);
            }
        }
        let mut found: Vec<Finding> = Vec::new();
        for (key, mut accesses) in fields {
            accesses.sort_by_key(|access| (visits.rank(&access.class).unwrap_or((true, u32::MAX)), access.order));
            found.extend(decide(&key, &declared[&key], &accesses));
        }
        found.sort_by(|left, right| {
            (&left.file, left.line, &left.message).cmp(&(&right.file, right.line, &right.message))
        });
        out.extend(found);
    }
}

fn decide(key: &(String, String), field: &Declared, accesses: &[Access]) -> Option<Finding> {
    if accesses.len() >= UNLOCKED_START && accesses[..UNLOCKED_START].iter().all(|access| !access.locked) {
        return None;
    }
    let count = |locked: bool, write: bool| {
        accesses
            .iter()
            .filter(|access| access.locked == locked && access.write == write)
            .count()
    };
    let (lr, lw, ur, uw) = (
        count(true, false),
        count(true, true),
        count(false, false),
        count(false, true),
    );
    let own_locked = accesses.iter().any(|access| access.here && access.class == key.0);
    let used = lr + ur > 0 && lw + uw > 0;
    let half = lr + lw >= ur + uw;
    let weighted = ur == 0 || 5 * (lr + 2 * lw) + 12 >= 8 * (ur + 2 * uw);
    let written = uw > 0 || accesses.iter().any(|access| !access.locked && access.busy);
    if !written || !used || !own_locked || !half || !weighted {
        return None;
    }
    let first = accesses.iter().find(|access| !access.locked)?;
    let share = 100 * (lr + lw) / accesses.len();
    let message = format!(
        "Inconsistent synchronization of {}; locked {share}% of time",
        field.binary
    );
    Some(Finding {
        file: first.file.clone(),
        line: first.line,
        column: 1,
        rule: PATTERN.to_string(),
        message,
        symbol: Some(format!("member:{}", field.binary)),
        priority: Some(2),
        arguments: Some(vec![field.binary.clone(), share.to_string()]),
        end: None,
    })
}
