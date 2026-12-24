//! `row-change-without-effect`: a change to a Mongoose document or a Sequelize instance that the library drops. Not built
//! yet: it reads the files and reports nothing.
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

pub fn run(args: &[String]) {
    let check = Check {
        considered: |name| has_extension(name, EXTENSIONS),
        concerned: |_| true,
        found: |_| Some(BTreeMap::new()),
    };
    each_file("row-change-without-effect", args, check);
}
