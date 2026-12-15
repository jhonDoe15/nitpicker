//! The rules, each module a group of them that read the same parts of the tree.
mod assertions;
pub mod backtracking;
mod class_sets;
pub mod classes;
mod disjunctions;
mod groups;
mod look;
mod quantifiers;
mod quantity;
mod sets;
pub mod usage;

use super::run::Run;

pub fn check(run: &mut Run) {
    groups::check(run);
    quantifiers::check(run);
    assertions::check(run);
    classes::check(run);
    sets::check(run);
    look::check(run);
    quantity::check(run);
    class_sets::check(run);
    backtracking::check(run);
    usage::check_pattern(run);
    disjunctions::check(run);
}
