//! An evaluated ESLint config, as data, and what it says about each file of a project.
pub mod command;
mod decorated;
mod entries;
mod groups;
mod matching;
#[cfg(test)]
mod tests;

pub use entries::ordered::Ordered;
