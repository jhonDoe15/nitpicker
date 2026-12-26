mod arms;
mod choices;
mod climb;
mod decide;
mod told;

pub use arms::asks_about_the_database;
pub use climb::Follower;
pub use told::{answers, flags, tells};

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Result,
    Option { failed_is_none: bool },
    Truth { good: bool },
    Default,
    Flag,
    Handed,
}

impl Value {
    pub fn is_plain(self) -> bool {
        matches!(self, Value::Default | Value::Flag | Value::Handed)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Choice {
    pub failed: Vec<Option<u32>>,
    pub worked: Vec<Option<u32>>,
    pub is_one_enough: bool,
}

#[derive(Debug, Default)]
pub struct Followed {
    pub is_passed: bool,
    pub is_stopped: bool,
    pub is_unclear: bool,
    pub is_told: bool,
    pub is_used: bool,
    pub is_awaited: bool,
    pub choices: HashMap<u32, Choice>,
    pub asked: Vec<u32>,
    pub handlers: Vec<u32>,
}
