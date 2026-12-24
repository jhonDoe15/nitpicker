mod compare;
mod java;
pub mod json;

pub use compare::{Finding, Source, findings};

pub const RULE: &str = "persisted-enum-changed";
