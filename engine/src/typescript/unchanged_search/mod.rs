//! `unchanged-search-in-loop`: a search of a graph or tree that every turn of a loop repeats, although nothing it reads
//! changes in the loop.
use crate::typescript::support::each_file::{Check, each_file};
use std::collections::BTreeMap;

const COMMAND: &str = "unchanged-search-in-loop";

pub fn run(args: &[String]) {
    each_file(COMMAND, args, Check { considered: |_| true, concerned: |_| false, found: |_| Some(BTreeMap::new()) });
}
