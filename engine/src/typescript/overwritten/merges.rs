//! `overwritten-merge`: a value that is made from `options.key` and then replaced by the same `options.key`, because
//! `...options` comes after it. Finds nothing yet: `tests/overwritten/merges` says what it has to report.
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

const COMMAND: &str = "overwritten-merge";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn run(args: &[String]) {
    let considered = |relative: &str| has_extension(relative, &EXTENSIONS);
    each_file(COMMAND, args, Check { considered, concerned: |_| true, found: |_| Some(BTreeMap::new()) });
}
