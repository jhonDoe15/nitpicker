//! Patterns about how a class defines equality: `equals` it inherits without looking at its own fields,
//! `compareTo` without `equals`, an `equals` that casts its argument unchecked, and one that tests it for an
//! incompatible type, and `equals` without a `hashCode` of its own.
mod added;
mod casts;
mod equals;
mod hashcode;
mod identity;
mod incompatible;

use super::Context;
use super::classes::Shape;

pub const PATTERNS: [&[&str]; 4] = [
    equals::PATTERNS,
    casts::PATTERNS,
    incompatible::PATTERNS,
    hashcode::PATTERNS,
];

pub fn check(context: &Context, shape: &Shape) {
    equals::check(context, shape);
    casts::check(context, shape);
    incompatible::check(context, shape);
    if context.wants(hashcode::PATTERNS) {
        hashcode::check(context, shape);
    }
}
