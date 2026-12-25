//! no-missing-g-flag: a regular expression without `g` given to `String#matchAll` or `String#replaceAll`, for every
//! regular expression the plugin finds, its pattern known or not.
use super::super::super::Found;
use super::super::super::usage::types::Tracker;
use super::super::super::usage::{Ref, references};
use super::{MISSING_G, Span, known_method, span};
use crate::typescript::rules::support::scope::Scopes;

pub fn check<'v>(
    scopes: &Scopes<'_, 'v>,
    tracker: &Tracker<'_, '_, 'v>,
    found: &[Found<'v>],
    reports: &mut Vec<(&'static str, Span, String)>,
) {
    for regexp in found {
        let Some(flags) = &regexp.flags else { continue };
        if flags.contains('g') {
            continue;
        }
        for reference in references(scopes, regexp.node) {
            let Ref::Argument(node, call) = reference else { continue };
            if call.nodes("arguments").first() != Some(&node) {
                continue;
            }
            let Some((object, method)) = known_method(call, &[("matchAll", 1), ("replaceAll", 2)]) else {
                continue;
            };
            if !tracker.is_string(object) {
                continue;
            }
            let message = format!(
                "The pattern given to the argument of `String#{method}()` requires the `g` flag, but is missing it."
            );
            reports.push((MISSING_G, span(node), message));
        }
    }
}
