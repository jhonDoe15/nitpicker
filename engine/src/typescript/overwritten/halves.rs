//! `overwritten-optional-spread`: two optional spreads that each set one half of the same condition, so that only the
//! last one is left. Finds nothing yet: `tests/overwritten/halves` says what it has to report.
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

const COMMAND: &str = "overwritten-optional-spread";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn run(args: &[String]) {
    let considered = |relative: &str| has_extension(relative, &EXTENSIONS);
    each_file(COMMAND, args, Check { considered, concerned: |_| true, found: |_| Some(BTreeMap::new()) });
}
