//! `ignored-falsy-value`: a `0`, `false` or empty text that a caller gives and the code treats as not given. Finds
//! nothing yet: `tests/ignored_falsy_value` says what it has to report.
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

pub fn run(args: &[String]) {
    let considered = |relative: &str| has_extension(relative, EXTENSIONS);
    each_file("ignored-falsy-value", args, Check { considered, concerned: |_| true, found: |_| Some(BTreeMap::new()) });
}
