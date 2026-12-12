//! Reads that run one after another though none uses another's result. Ported from the `waterfalls` folder of the
//! plugin: `read-calls.mts` and `project-reads/`.
mod exported_functions;
pub mod no_sequential_independent_reads;
mod project_reads;
mod read_calls;
mod read_only_bodies;
