//! `unverified-token-trusted`: a token from the caller that is only decoded, never verified, and then says who the
//! caller is or what they may do. Not built yet: it reads the files and reports nothing.
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

pub fn run(args: &[String]) {
    let check = Check {
        considered: |name| has_extension(name, EXTENSIONS),
        concerned: |_| true,
        found: |_| Some(BTreeMap::new()),
    };
    each_file("unverified-token-trusted", args, check);
}
