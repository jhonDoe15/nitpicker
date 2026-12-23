//! Rules on serde's derive: variants an untagged enum never produces, and fields left out of the
//! output that cannot be read back. Both read the file's serde attributes through `model::Serde`.
pub(crate) mod attrs;
pub(crate) mod model;
pub mod skipped;
#[cfg(test)]
mod tests;
pub mod untagged;
