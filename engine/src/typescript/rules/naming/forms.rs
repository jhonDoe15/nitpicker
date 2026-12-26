use crate::wording::CASE_CHANGE;
use regex::Regex;
use std::sync::LazyLock;

pub static CONSTANT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z][A-Z0-9_]*$").expect("pattern"));
pub static LONG_CONSTANT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z][A-Z0-9_]+$").expect("pattern"));
pub static COMPONENT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z][A-Za-z0-9]*$").expect("pattern"));
pub static HOOK_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("^use[A-Z0-9]").expect("pattern"));
pub static IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Za-z_$][A-Za-z0-9_$]*$").expect("pattern"));
pub static ESCAPE_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)escape|quote").expect("pattern"));
pub static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new("[A-Za-z_][0-9A-Za-z_]*").expect("pattern"));
static CAPITAL_RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new("([A-Z]+)([A-Z][a-z])").expect("pattern"));

pub fn split_capital_runs(name: &str) -> String {
    CAPITAL_RUN.replace_all(name, "$1 $2").into_owned()
}

pub fn spaced_words(name: &str) -> String {
    split_capital_runs(&CASE_CHANGE.replace_all(name, "$1 $2"))
}
