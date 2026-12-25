//! Where the result of a page goes: `whole_result.rs` and `counted_source.rs`.
mod counted_source;
mod whole_result;

pub use counted_source::is_counted_source;
pub use whole_result::{Cap, Subject, is_whole_result};
