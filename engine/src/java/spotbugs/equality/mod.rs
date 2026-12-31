//! Patterns about how a class defines equality: `equals` it inherits without looking at its own fields,
//! `compareTo` without `equals`, an `equals` that casts its argument unchecked, and one that tests it for an
//! incompatible type, `equals` without a `hashCode` of its own, a hashed collection of such a class, `equals` and
//! `compareTo` of another type than `Object`, and an `equals` that tests something unusual.
mod added;
mod asked;
mod casts;
mod covariant;
pub mod equals;
mod hashcode;
mod identity;
mod incompatible;
pub mod unhashable;
mod unusual;

pub use incompatible::tested;

use super::Context;
use super::classes::Shape;

pub const PATTERNS: [&[&str]; 7] = [
    equals::PATTERNS,
    casts::PATTERNS,
    incompatible::PATTERNS,
    hashcode::PATTERNS,
    unusual::PATTERNS,
    covariant::PATTERNS,
    unhashable::PATTERNS,
];

pub fn check(context: &Context, shape: &Shape) {
    equals::check(context, shape);
    casts::check(context, shape);
    incompatible::check(context, shape);
    unusual::check(context, shape);
    covariant::check(context, shape);
    if context.wants(unhashable::PATTERNS) {
        unhashable::declared(context, shape);
    }
    if context.wants(hashcode::PATTERNS) {
        hashcode::check(context, shape);
    }
}
