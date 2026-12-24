//! `request-without-route`: a request to an address of the own Next.js app that no route serves, or with a method that
//! the route does not accept. Not built yet: it reads the files and reports nothing.
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

pub fn run(args: &[String]) {
    let check = Check {
        considered: |name| has_extension(name, EXTENSIONS),
        concerned: |_| true,
        found: |_| Some(BTreeMap::new()),
    };
    each_file("request-without-route", args, check);
}
