//! Batches of independent inputs: the callbacks that can fail for one input and the handling around them. Ported
//! from `batch-inputs.mts` and `failing-operations.mts`.
pub(crate) mod failing;
mod inputs;
pub mod no_all_or_nothing_batch;
