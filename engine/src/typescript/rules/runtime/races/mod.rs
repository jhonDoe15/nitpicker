//! `Promise.race` against a timeout: the operations that lose the race and keep running.
pub mod entries;
mod lifetime;
mod syntax;
mod timers;
pub mod timeout_abandons_operation;
