//! The loops that run one query for a whole part of the work: numbered pages and worker loops, and what changes
//! from one pass of a loop to the next.
pub mod counted;
pub mod numbered_pages;
pub mod page_reads;
pub mod pass_changes;
mod steady_names;
pub mod worker_loops;
