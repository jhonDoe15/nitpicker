//! What a pass of a loop does, for the rules on loops: whether the loop comes back, whether a callback runs for more
//! than one element, and whether an element left out is recorded.
pub mod leaving;
#[cfg(test)]
mod leaving_tests;
pub mod optional;
pub mod recorded;
#[cfg(test)]
mod tests;
