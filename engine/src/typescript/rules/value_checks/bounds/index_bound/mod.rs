//! `no-index-bound-off-by-one`: a bound check that lets an index equal to the length through before a read at that
//! index.
mod forms;
mod rule;

pub use rule::check;
