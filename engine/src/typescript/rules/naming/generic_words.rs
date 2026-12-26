//! `generic-names`: whether a file, folder or type name ends in a word that says nothing (utils, helpers, common,
//! misc, a manager that is not one of the accepted roles), after a trailing wrapper word such as `functions`.
use super::forms::spaced_words;

const GENERIC_WORDS: &[&str] = &[
    "util",
    "utils",
    "utility",
    "utilities",
    "helper",
    "helpers",
    "manager",
    "managers",
    "common",
    "commons",
    "misc",
    "miscellaneous",
];
const MANAGER_ROLES: &[&str] = &[
    "authentication",
    "transaction",
    "cache",
    "entity",
    "session",
    "connection",
    "lock",
    "resource",
];
const CONTAINER_WORDS: &[&str] = &[
    "functions",
    "funcs",
    "methods",
    "module",
    "modules",
    "mixin",
    "mixins",
    "base",
    "classes",
];
const MANAGER_WORDS: &[&str] = &["manager", "managers"];

fn name_words(name: &str) -> Vec<String> {
    spaced_words(name)
        .split(|character: char| !character.is_ascii_alphanumeric())
        .map(|word| {
            word.to_ascii_lowercase()
                .trim_end_matches(|character: char| character.is_ascii_digit())
                .to_string()
        })
        .filter(|word| !word.is_empty() && word != "v")
        .collect()
}

fn judged_words(name: &str) -> Vec<String> {
    let mut words = name_words(name);
    let wrapper = words
        .last()
        .is_some_and(|last| CONTAINER_WORDS.contains(&last.as_str()) || last == "impl");
    if words.len() > 1 && wrapper {
        words.pop();
    }
    words
}

pub fn is_generic_name(name: &str) -> bool {
    let words = judged_words(name);
    let Some(last) = words.last() else { return false };
    let manager_role = MANAGER_WORDS.contains(&last.as_str())
        && words.len() >= 2
        && MANAGER_ROLES.contains(&words[words.len() - 2].as_str());
    GENERIC_WORDS.contains(&last.as_str()) && !manager_role
}

pub fn last_word(name: &str) -> Option<String> {
    judged_words(name).pop()
}
