//! Output of a child process read whole through a fixed-size buffer.
pub mod growing_commands;
mod limits;
pub mod no_buffered_growing_output;
mod number_text;
pub(crate) mod output_uses;
