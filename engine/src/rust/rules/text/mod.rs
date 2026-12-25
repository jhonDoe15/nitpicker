//! Rules from engine bugs (#3379): text sliced at byte offsets, and worker pool settings that never apply.
mod boundary;
pub mod byte_slice;
mod judged;
pub mod pools;
mod strings;
#[cfg(test)]
mod tests;
