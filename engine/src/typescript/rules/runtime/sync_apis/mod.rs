//! Synchronous Node APIs inside async functions and request handlers. Ported from `sync-node-apis.mts` and
//! `async-contexts.mts`.
pub(in crate::typescript::rules) mod contexts;
pub(in crate::typescript::rules) mod families;
mod fixes;
pub(in crate::typescript::rules) mod followed;
pub(in crate::typescript::rules) mod handlers;
pub mod no_sync_node_api_in_async;
