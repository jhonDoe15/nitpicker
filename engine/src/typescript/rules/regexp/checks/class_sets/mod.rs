//! Rules on the elements of a class: no-dupe-characters-character-class, simplify-set-operations.
mod cover;
mod dupes;
mod operations;

use crate::typescript::rules::regexp::run::Run;

pub fn check(run: &mut Run) {
    dupes::check(run);
    operations::check(run);
}
