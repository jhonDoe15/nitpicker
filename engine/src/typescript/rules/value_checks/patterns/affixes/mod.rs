//! `no-prefix-without-boundary` and `no-unanchored-affix-replace`.
mod boundaries;
mod names;
mod no_prefix;
mod no_replace;
mod writes;

use crate::typescript::rules::Context;

pub fn no_prefix_without_boundary(context: &mut Context) {
    no_prefix::check(context);
}

pub fn no_unanchored_affix_replace(context: &mut Context) {
    no_replace::check(context);
}
