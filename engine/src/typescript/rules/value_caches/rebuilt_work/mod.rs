//! Rules about work rebuilt per call or per pass: the `rebuilt-work` rules of the ESLint plugin.
mod cache_per_unit;
mod call_sites;
mod fixed_sources;
mod scan_per_call;

use crate::typescript::rules::Context;

pub fn no_cache_per_inner_unit(context: &mut Context) {
    cache_per_unit::check(context);
}

pub fn no_scan_per_call_over_fixed_collection(context: &mut Context) {
    scan_per_call::check(context);
}
