mod compare;
mod java;

pub use compare::{Source, findings};

pub const RULE: &str = "persisted-enum-changed";
