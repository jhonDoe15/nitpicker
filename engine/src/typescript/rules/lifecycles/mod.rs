//! Rules about what a long-lived scope keeps and what its close function does with it.
pub mod close_scopes;
mod closed_keys;
pub mod collections;
pub mod no_add_only_collection;
mod pending_values;
pub mod settle_pending_on_close;
