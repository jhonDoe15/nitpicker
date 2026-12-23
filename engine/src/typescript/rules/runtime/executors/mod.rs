//! `new Promise` executors that wait on events, streams or callbacks: `executor-sources.mts` and the rules built
//! on it.
mod callbacks;
mod child_close;
mod nodes;
pub mod promise_wait_deadline;
pub mod require_promise_reject;
mod sources;
