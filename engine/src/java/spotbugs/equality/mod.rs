//! Patterns about how a class defines equality: `equals` it inherits without looking at its own fields,
//! `compareTo` without `equals`, an `equals` that casts its argument unchecked, and one that tests it for an
//! incompatible type, `equals` without a `hashCode` of its own, and an `equals` that tests something unusual.
mod added;
mod asked;
mod casts;
pub mod equals;
mod hashcode;
mod identity;
mod incompatible;
mod unusual;

use super::Context;
use super::classes::Shape;

pub const PATTERNS: [&[&str]; 5] = [
    equals::PATTERNS,
    casts::PATTERNS,
    incompatible::PATTERNS,
    hashcode::PATTERNS,
    unusual::PATTERNS,
];

pub fn check(context: &Context, shape: &Shape) {
    equals::check(context, shape);
    casts::check(context, shape);
    incompatible::check(context, shape);
    unusual::check(context, shape);
    if context.wants(hashcode::PATTERNS) {
        hashcode::check(context, shape);
    }
}
