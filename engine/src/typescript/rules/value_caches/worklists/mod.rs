//! Rules about worklist loops: bounded only by depth, or joining into a state the transfer shrinks.
mod depth_only;
mod file_calls;
mod loops;
mod shrinking;

pub use depth_only::no_depth_only_worklist;
pub use shrinking::no_shrinking_worklist_join;
