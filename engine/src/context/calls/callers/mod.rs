//! Rules that judge a function by what all of its callers do with its result.
pub mod repeated;
pub mod unread;

use super::{Call, Function};
use std::collections::HashSet;

const COMPONENTS: &[&str] = &[".vue", ".svelte", ".astro", ".mdx"];

/// Whether what a caller does with the result may stand in a template the facts do not read.
fn templated(call: &Call) -> bool {
    COMPONENTS.iter().any(|ending| call.file.ends_with(ending))
}

/// The production calls of a function every caller of which is known and read whole.
fn production<'f>(function: &'f Function, tests: &HashSet<&str>) -> Option<Vec<&'f Call>> {
    let judged = function.incomplete.is_none()
        && !tests.contains(function.file.as_str())
        && !function.calls.iter().any(templated);
    judged.then(|| function.calls.iter().filter(|call| !call.test).collect())
}
