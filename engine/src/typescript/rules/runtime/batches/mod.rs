//! Batches of independent inputs: the callbacks that can fail for one input and the handling around them.
pub(crate) mod failing;
mod inputs;
pub mod no_all_or_nothing_batch;
