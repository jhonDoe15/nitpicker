//! `new Promise` executors that wait on events, streams or callbacks, and the rules built on their sources.
mod callbacks;
mod nodes;
pub mod promise_wait_deadline;
pub mod require_promise_reject;
mod sources;
