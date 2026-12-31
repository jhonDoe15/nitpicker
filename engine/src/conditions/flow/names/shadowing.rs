//! The names a unit declares itself, its local functions included, which hide a helper or a library function.
use super::declared_names;
use crate::conditions::node::{Names, Tree, each};
use regex::Regex;
use std::sync::LazyLock;

static LOCAL_FUNCTION: LazyLock<Regex> = LazyLock::new(|| {
    let receiver = r"(?:<[^>]*>\s*)?(?:[A-Za-z0-9_$.<>?]+\.)?";
    Regex::new(&format!(
        r"(?s)^function_declaration:.*?(?-u:\b)fun\s+{receiver}([A-Za-z0-9_$]+)\s*\("
    ))
    .expect("the pattern of a local function")
});

pub fn shadowed_names(tree: &Tree) -> Names {
    let mut names = declared_names(tree);
    each(tree, &mut |node| {
        let value = node.value.as_deref().filter(|_| node.is("statement"));
        let function = value
            .filter(|value| value.starts_with("function_declaration:"))
            .and_then(|value| LOCAL_FUNCTION.captures(value));
        if let Some(function) = function {
            names.insert(function[1].into());
        }
    });
    names
}
