//! Ports of PMD's naming convention rules written in Java.
mod fields;
mod linguistic;
mod members;
mod types;

pub use members::is_final;
pub use types::{has_supertypes, printable_kind};

use super::Port;
use crate::java::java_regex;
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use fancy_regex::Regex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Java's `StringUtils.capitalize`: a letter that has no single upper case letter stays.
pub fn capitalized(word: &str) -> String {
    let mut signs = word.chars();
    let first = signs.next().map_or_default(|first| {
        let mut upper = first.to_uppercase();
        upper
            .next()
            .filter(|_| upper.next().is_none())
            .unwrap_or(first)
            .to_string()
    });
    first + signs.as_str()
}

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "ClassNamingConventionsRule" => types::class_naming_conventions,
        "MethodNamingConventionsRule" => members::method_naming_conventions,
        "LocalVariableNamingConventionsRule" => members::local_variable_naming_conventions,
        "FormalParameterNamingConventionsRule" => members::formal_parameter_naming_conventions,
        "FieldNamingConventionsRule" => fields::field_naming_conventions,
        "LinguisticNamingRule" => linguistic::linguistic_naming,
        _ => return None,
    })
}

const CAMEL_CASE: &str = "[a-z][a-zA-Z0-9]*";
const PASCAL_CASE: &str = "[A-Z][a-zA-Z0-9]*";

/// The pattern that the names of one kind of declaration match: a property of the rule and its default.
struct Convention {
    property: &'static str,
    default: &'static str,
    kind: &'static str,
}

impl Convention {
    /// PMD's `checkMatches`: the whole name must match the property's pattern, else the rule reports the kind, the
    /// name and the pattern as written.
    fn check(&self, ctx: &Ctx, node: u32, name: &str) -> Option<Hit> {
        let written = ctx.property(self.property).unwrap_or(self.default);
        let is_broken = whole(written).is_some_and(|pattern| !pattern.is_match(name).unwrap_or(true));
        is_broken.then(|| hit_with(node, &[self.kind, name, written]))
    }
}

thread_local! {
    static WHOLE: RefCell<HashMap<String, Option<Rc<Regex>>>> = RefCell::new(HashMap::new());
}

/// A Java pattern that must match a whole text, or nothing when the engine cannot match it as Java does.
pub fn whole(written: &str) -> Option<Rc<Regex>> {
    WHOLE.with(|cache| {
        let built = || built(written, ("^(?:", ")$"));
        cache
            .borrow_mut()
            .entry(written.to_string())
            .or_insert_with(built)
            .clone()
    })
}

/// A Java pattern that may match any part of a text, under the same condition.
pub fn any_in(written: &str) -> Option<Rc<Regex>> {
    built(written, ("", ""))
}

fn built(written: &str, (before, after): (&str, &str)) -> Option<Rc<Regex>> {
    let rust = java_regex::translated(written)?;
    Regex::new(&format!("{before}{rust}{after}")).ok().map(Rc::new)
}

#[cfg(test)]
mod tests {
    use super::{java_regex, whole};

    fn unescaped(written: &str) -> String {
        let mut out = String::new();
        let mut rest = written;
        while let Some(at) = rest.find('%') {
            out.push_str(&rest[..at]);
            let code = u32::from_str_radix(&rest[at + 1..at + 5], 16).expect("hex");
            out.push(char::from_u32(code).expect("char"));
            rest = &rest[at + 5..];
        }
        out + rest
    }

    /// `java.util.regex` answers for patterns and names (`Pattern.matches` on JDK 21): a pattern the port translates
    /// must answer the same, and one it cannot translate is left to PMD.
    #[test]
    fn translated_patterns_match_as_java_does() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/expected/naming-regex-cases.tsv");
        let (mut checked, mut refused, mut wrong) = (0, std::collections::BTreeSet::new(), Vec::new());
        for line in std::fs::read_to_string(path).expect("cases").lines() {
            let parts: Vec<String> = line.split('\t').map(unescaped).collect();
            let [pattern, name, java] = parts.as_slice() else {
                panic!("bad line {line}")
            };
            let Some(regex) = whole(pattern) else {
                refused.insert(pattern.clone());
                continue;
            };
            checked += 1;
            if regex.is_match(name).expect("match") != (java == "1") {
                wrong.push(format!(
                    "{pattern} {name:?} java={java} rust={:?}",
                    java_regex::translated(pattern)
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(checked > 4000, "{checked}");
        let expected = [
            "\\p{InGreek}+",
            "\\p{IsLatin}+",
            "\\h+",
            "\\v+",
            "\\bab\\b",
            "(?u)(?i)é",
            "(?x)a b",
            "(a)\\1",
            "(?<n>a)b",
            "\\cA",
            "\\R",
            "\\x{41}b",
            "\\0101",
            "[&&a]",
            "[\\x{41}]",
            "[]a]",
            "[a&&&&b]",
            "[a&&]",
            "(?m)^[a-z]+$",
        ];
        let unexpected: Vec<&String> = refused
            .iter()
            .filter(|pattern| !expected.contains(&pattern.as_str()))
            .collect();
        assert!(unexpected.is_empty(), "{unexpected:?}");
    }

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
