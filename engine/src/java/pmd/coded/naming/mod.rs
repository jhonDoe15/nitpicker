//! Ports of PMD's naming convention rules written in Java.
mod members;
mod types;

pub use types::has_supertypes;

use super::Port;
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use fancy_regex::Regex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "ClassNamingConventionsRule" => types::class_naming_conventions,
        "MethodNamingConventionsRule" => members::method_naming_conventions,
        "LocalVariableNamingConventionsRule" => members::local_variable_naming_conventions,
        "FormalParameterNamingConventionsRule" => members::formal_parameter_naming_conventions,
        _ => return None,
    })
}

const CAMEL_CASE: &str = "[a-z][a-zA-Z0-9]*";
const PASCAL_CASE: &str = "[A-Z][a-zA-Z0-9]*";

/// PMD's `checkMatches`: the whole name must match the property's pattern, else the rule reports the kind, the name
/// and the pattern as written.
fn check(ctx: &Ctx, node: u32, property: &str, default: &str, kind: &str, name: &str, out: &mut Vec<Hit>) {
    let written = ctx.property(property).unwrap_or(default);
    if whole(written).is_some_and(|pattern| !pattern.is_match(name).unwrap_or(true)) {
        out.push(hit_with(node, &[kind, name, written]));
    }
}

thread_local! {
    static WHOLE: RefCell<HashMap<String, Option<Rc<Regex>>>> = RefCell::new(HashMap::new());
}

fn whole(written: &str) -> Option<Rc<Regex>> {
    WHOLE.with(|cache| {
        let built = || Regex::new(&format!("^(?:{})$", java_classes(written))).ok().map(Rc::new);
        cache.borrow_mut().entry(written.to_string()).or_insert_with(built).clone()
    })
}

/// Java's shorthand and POSIX classes are ASCII only, where the Rust engine's are Unicode.
const CLASSES: &[(&str, &str)] = &[
    ("w", "[0-9A-Za-z_]"),
    ("W", "[^0-9A-Za-z_]"),
    ("d", "[0-9]"),
    ("D", "[^0-9]"),
    ("s", "[ \\t\\n\\x0B\\f\\r]"),
    ("S", "[^ \\t\\n\\x0B\\f\\r]"),
    ("p{Lower}", "[a-z]"),
    ("p{Upper}", "[A-Z]"),
    ("p{Alpha}", "[a-zA-Z]"),
    ("p{Digit}", "[0-9]"),
    ("p{Alnum}", "[a-zA-Z0-9]"),
    ("p{javaLowerCase}", "\\p{Ll}"),
    ("p{javaUpperCase}", "\\p{Lu}"),
];

fn java_classes(written: &str) -> String {
    let mut out = String::with_capacity(written.len());
    let mut rest = written;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if let Some((java, rust)) = CLASSES.iter().find(|(java, _)| after.starts_with(java)) {
            out.push_str(rust);
            rest = &after[java.len()..];
        } else {
            let next = after.chars().next().map_or(0, char::len_utf8);
            out.push_str(&rest[at..at + 1 + next]);
            rest = &after[next..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::whole;

    #[test]
    fn java_classes_are_ascii_only() {
        let matches = |pattern: &str, name: &str| whole(pattern).expect("pattern").is_match(name).expect("match");
        assert!(matches("[a-z]\\w*", "aB_9"));
        assert!(!matches("[a-z]\\w*", "a\u{e9}"));
        assert!(!matches("\\d+", "\u{663}"));
        assert!(matches("[\\w&&[^_]]+", "ab"));
        assert!(matches("\\p{Lower}\\p{Alnum}*", "ab1"));
        assert!(!matches("\\p{Lower}+", "\u{e9}"));
        assert!(matches("a\\\\w", "a\\w"));
    }
}
