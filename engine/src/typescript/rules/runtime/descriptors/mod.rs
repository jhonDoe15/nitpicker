//! File descriptors and `FileHandle`s opened and never closed. Ported from `descriptor-calls.mts`.
mod calls;
pub mod no_unclosed_file_descriptor;
