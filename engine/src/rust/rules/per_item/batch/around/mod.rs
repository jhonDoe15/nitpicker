pub mod branch;
pub mod data;
pub mod order;
pub mod place;
mod record;

use crate::rust::rules::per_item::batch::Statement;
use crate::rust::rules::per_item::batch::miss::{binds_new_id, keeps_new_id, stops_early};
use crate::rust::rules::support::View;
use branch::{changes_the_schema, in_a_scope_of_its_own, on_a_miss, on_a_path_that_leaves, picks_one, shows_progress};
use order::{adds_to_what_it_reads, changes_twice, locks_rows, reads_what_it_writes};

pub fn worth_it(view: &View, around: u32, call: u32) -> bool {
    let left = place::one_off(view, around)
        || on_a_miss(view, around, call)
        || on_a_path_that_leaves(view, around, call)
        || picks_one(view, around, call)
        || in_a_scope_of_its_own(view, around, call)
        || changes_the_schema(view, around)
        || stops_early(view, around)
        || shows_progress(view, around)
        || locks_rows(view, around);
    !left && data::walks_data(view, around)
}

pub fn movable(view: &View, around: u32, call: u32, found: Statement) -> bool {
    !branch::one_of_several_actions(view, around, call, Some(found))
        && !(found != Statement::Lookup && branch::after_a_failure_that_skips(view, around, call))
        && !changes_twice(view, around, call)
        && !adds_to_what_it_reads(view, around, call)
        && !(found == Statement::Insert && (keeps_new_id(view, around, call) || binds_new_id(view, around, call)))
        && !(found == Statement::Lookup && reads_what_it_writes(view, around, call))
}
