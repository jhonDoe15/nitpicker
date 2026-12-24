//! `failed-read-as-empty`: a read whose failure becomes an empty value, and a change or a claim of success that relies
//! on that value. Not built yet: it reads the files and reports nothing.
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

pub fn run(args: &[String]) {
    let check = Check {
        considered: |name| has_extension(name, EXTENSIONS),
        concerned: |_| true,
        found: |_| Some(BTreeMap::new()),
    };
    each_file("failed-read-as-empty", args, check);
}
