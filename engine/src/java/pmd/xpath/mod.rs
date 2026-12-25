//! XPath 3.1 over the PMD-shaped tree, enough of it to run PMD's XPath rules as they are written.
pub mod attributes;
pub mod eval;
pub mod library;
pub mod parse;
pub mod quick;
pub mod value;
pub mod vouched;
pub mod extra;
pub mod facts;
#[cfg(test)]
mod node_names;
