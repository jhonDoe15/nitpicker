//! Null branches that fall through, shared stateful regexes, unbounded prefixes and affix replaces, sort
//! comparators and untested round trips.
mod affixes;
mod comparators;
mod null_branches;

pub use null_branches::{callee_name, is_leaving_call, throwing_names};
mod round_trips;
mod shared_regex;

pub use affixes::{no_prefix_without_boundary, no_unanchored_affix_replace};
pub use comparators::no_inconsistent_comparator;
pub use null_branches::no_null_branch_fall_through;
pub use round_trips::untested_round_trip;
pub use shared_regex::no_shared_stateful_regex;
