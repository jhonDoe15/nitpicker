//! The rules, each module a group of them that read the same parts of the tree.
mod assertions;
pub mod classes;
mod groups;
mod quantifiers;
mod sets;

use super::run::Run;

pub fn check(run: &mut Run) {
    groups::check(run);
    quantifiers::check(run);
    assertions::check(run);
    classes::check(run);
    sets::check(run);
}
