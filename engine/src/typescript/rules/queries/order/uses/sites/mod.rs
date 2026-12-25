//! Where the result of a page goes: `whole_result.rs`, `counted_source.rs` and `carried.rs`.
mod carried;
mod counted_source;
mod whole_result;

pub use carried::{
    called_name, carrier_call, is_passed_on, is_settled_list, is_wait, mapping_callback, parallel_pattern, then_call,
};
pub use counted_source::is_counted_source;
pub use whole_result::{Cap, Subject, is_whole_result};
