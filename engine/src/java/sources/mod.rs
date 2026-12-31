//! The Java and Kotlin sources of a project's build modules, as `projectSourceFiles` of
//! `adapters/review-rules/java-sources.mts` picks them, without the generated ones. Kotlin files are parsed in Node,
//! which picks its own.
mod configs;
mod generated;
mod listed;
mod selection;
#[cfg(test)]
mod tests;

pub use listed::{Listed, listed};
pub use selection::{Listing, Module, Request, select};
