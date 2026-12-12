//! Index bound, count and NaN check rules.
pub(crate) mod guard;
mod index_bound;
mod nan_only;
mod negative_count;

use crate::typescript::rules::Context;

pub fn no_index_bound_off_by_one(context: &mut Context) {
    index_bound::check(context);
}

pub fn no_negative_count(context: &mut Context) {
    negative_count::check(context);
}

pub fn no_nan_only_check(context: &mut Context) {
    nan_only::check(context);
}
