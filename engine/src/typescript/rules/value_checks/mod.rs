//! Rules about index bounds, counts, NaN checks, boolean flag parameters, precondition messages, URL parsing and
//! prototype keys. They all read the ESTree-shaped view.
pub(crate) mod bounds;
mod flags;
mod patterns;

pub use patterns::{callee_name, is_leaving_call, throwing_names};
mod preconditions;
mod prototype_keys;
mod url_parse;

use super::Rule;

pub const RULES: &[(&str, Rule)] = &[
    ("no-index-bound-off-by-one", bounds::no_index_bound_off_by_one),
    ("no-negative-count", bounds::no_negative_count),
    ("no-nan-only-check", bounds::no_nan_only_check),
    ("no-boolean-flag-parameter", flags::no_boolean_flag_parameter),
    (
        "no-mismatched-precondition-message",
        preconditions::no_mismatched_precondition_message,
    ),
    ("no-unhandled-url-parse", url_parse::no_unhandled_url_parse),
    ("no-prototype-key-access", prototype_keys::no_prototype_key_access),
    ("no-null-branch-fall-through", patterns::no_null_branch_fall_through),
    ("no-shared-stateful-regex", patterns::no_shared_stateful_regex),
    ("no-prefix-without-boundary", patterns::no_prefix_without_boundary),
    ("no-unanchored-affix-replace", patterns::no_unanchored_affix_replace),
    ("no-inconsistent-comparator", patterns::no_inconsistent_comparator),
    ("untested-round-trip", patterns::untested_round_trip),
];
