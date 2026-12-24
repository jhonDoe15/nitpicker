//! `unrounded-cents`: a price that is multiplied by 100 and cut off or passed on without rounding. Finds nothing yet:
//! `tests/unrounded_cents` says what it has to report.
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

pub fn run(args: &[String]) {
    let considered = |relative: &str| has_extension(relative, EXTENSIONS);
    each_file("unrounded-cents", args, Check { considered, concerned: |_| true, found: |_| Some(BTreeMap::new()) });
}
