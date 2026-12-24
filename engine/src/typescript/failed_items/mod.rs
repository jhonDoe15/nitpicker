//! `failed-items-ignored`: a batch of changes where some items can fail, nobody looks at which, and later code goes on
//! as if all had worked. Not built yet: it reads the files and reports nothing.
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

pub fn run(args: &[String]) {
    let check = Check {
        considered: |name| has_extension(name, EXTENSIONS),
        concerned: |_| true,
        found: |_| Some(BTreeMap::new()),
    };
    each_file("failed-items-ignored", args, check);
}
