//! `no-index-bound-off-by-one`: a bound check that lets an index equal to the length through before a read at that
//! index. Ported from `no-index-bound-off-by-one.mts`.
mod forms;
mod rule;

pub use rule::check;
