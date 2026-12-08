//! Rules about the memory of child processes: the settings that keep their heaps bounded and the places that start
//! them in bulk.
pub mod child_calls;
mod env;
pub mod repeated_starts;
pub mod require_go_collector_setting;
pub mod require_jvm_heap_goal;
