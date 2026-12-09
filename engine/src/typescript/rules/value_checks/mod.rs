//! Rules about index bounds, counts, NaN checks, boolean flag parameters, precondition messages, URL parsing and
//! prototype keys. They all read the ESTree-shaped view.
mod bounds;
mod flags;
mod preconditions;
mod prototype_keys;
mod url_parse;

use super::Rule;

pub const RULES: &[(&str, Rule)] = &[
    ("no-index-bound-off-by-one", bounds::no_index_bound_off_by_one),
    ("no-negative-count", bounds::no_negative_count),
    ("no-nan-only-check", bounds::no_nan_only_check),
    ("no-boolean-flag-parameter", flags::no_boolean_flag_parameter),
    ("no-mismatched-precondition-message", preconditions::no_mismatched_precondition_message),
    ("no-unhandled-url-parse", url_parse::no_unhandled_url_parse),
    ("no-prototype-key-access", prototype_keys::no_prototype_key_access),
];
