//! What every runner needs to know about a project, whatever its language.
#![allow(dead_code, reason = "the runners that use this move here one by one")]
pub mod coupling;
pub mod cycles;
pub mod design;
pub mod exceptions;
pub mod facts;
pub mod features;
pub mod glob;
pub mod identity;
pub mod limits;
pub mod patterns;
pub mod rows;

use crate::typescript::js_regex::characters::is_space;
use std::cmp::Ordering;

/// The order JavaScript sorts strings in. It differs from Rust's where a character outside the Basic Multilingual
/// Plane meets one of its last blocks.
pub fn by_code_units(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

pub fn is_js_space(character: char) -> bool {
    is_space(u32::from(character))
}

/// `text.trim()` in JavaScript, which counts other characters as white space than Rust does.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}
