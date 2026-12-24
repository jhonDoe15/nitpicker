//! Work a Rust call leaves running: a spawned task or thread whose handle nothing awaits, made by the call itself
//! or by the functions it runs. Read from the sources and the crate model, so only calls named by a path, `self.` or
//! `Self::` are followed. A handle that is awaited, joined, returned or passed on is not a start.
pub mod command;
mod handles;
mod index;
mod spawns;
mod summaries;

#[allow(unused_imports)]
pub use command::model;

/// One piece of work that is started and not waited for.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    /// `task`, `blocking`, `thread` or `pool`.
    pub via: &'static str,
    /// Whether the handle is kept where the code may join or abort it: a field, or a handle that is aborted.
    pub waited: bool,
    /// The path of the function that runs apart; empty when the code does not name one.
    pub task: String,
    /// The file and line of the spawn.
    pub site: (usize, usize),
    /// The calls from the one asked about down to the spawn.
    pub path: Vec<String>,
}
