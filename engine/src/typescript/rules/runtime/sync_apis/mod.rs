//! Synchronous Node APIs inside async functions and request handlers. Ported from `sync-node-apis.mts` and
//! `async-contexts.mts`.
pub(in crate::typescript::rules) mod contexts;
mod families;
mod followed;
mod handlers;
pub mod no_sync_node_api_in_async;
