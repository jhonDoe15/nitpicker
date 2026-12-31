use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::{Value, json};

use crate::java::source_text::{answer_per_file, blanked, spaced_as_javascript};

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("a valid pattern"));
    };
}

pattern!(
    PACKAGE,
    r"(?:^|[\n\r\x{2028}\x{2029}])\s*package\s+([A-Za-z0-9_.]+)(?:\s*;|\s*[\n\r\x{2028}\x{2029}]|\s*$)"
);
pattern!(
    DECLARATION,
    r"(?-u:\b)(?:class|interface|enum|record|object)\s+([A-Za-z_$][A-Za-z0-9_$]*)"
);
pattern!(MAIN, r"(?-u:\b)static\s+(?:final\s+)?void\s+main\s*\(");

fn depths_of(code: &str) -> Vec<i64> {
    let mut depth = 0;
    let after = code.bytes().map(|byte| {
        depth += i64::from(byte == b'{' || byte == b'(') - i64::from(byte == b'}' || byte == b')');
        depth
    });
    std::iter::once(0).chain(after).collect()
}

fn body_of<'a>(code: &'a str, depths: &[i64], start: usize) -> &'a str {
    let depth = depths[start];
    let Some(open) = (start..code.len()).find(|&at| depths[at] == depth && code.as_bytes()[at] == b'{') else {
        return "";
    };
    let close = (open + 1..=code.len())
        .find(|&at| depths[at] == depth)
        .unwrap_or(code.len());
    &code[open..close]
}

fn is_keyword_name(name: &str) -> bool {
    ["class", "interface"].iter().any(|word| {
        name.strip_prefix(word)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('$'))
    })
}

fn declarations(source: &str) -> Vec<Value> {
    let code = blanked(&spaced_as_javascript(source), false);
    let depths = depths_of(&code);
    let package = PACKAGE
        .captures(&code)
        .map_or("", |found| found.get(1).map_or("", |name| name.as_str()));
    let mut position = 0;
    let mut newlines = (0, 1);
    let mut found_declarations = Vec::new();
    while let Some(found) = DECLARATION.captures_at(&code, position) {
        let (start, end, name) = parts(&found);
        if is_keyword_name(name) {
            position = start + 1;
            continue;
        }
        position = end;
        if depths[start] != 0 {
            continue;
        }
        newlines = (start, newlines.1 + code[newlines.0..start].matches('\n').count());
        let qualified = if package.is_empty() {
            name.to_owned()
        } else {
            format!("{package}.{name}")
        };
        let entry_point = MAIN.is_match(body_of(&code, &depths, start));
        found_declarations.push(json!([qualified, { "line": newlines.1, "entryPoint": entry_point }]));
    }
    found_declarations
}

fn parts<'a>(found: &Captures<'a>) -> (usize, usize, &'a str) {
    let whole = found.get(0).expect("a match");
    (
        whole.start(),
        whole.end(),
        found.get(1).map_or("", |name| name.as_str()),
    )
}

pub fn run(args: &[String]) {
    answer_per_file("java-declarations", args, declarations);
}

#[cfg(test)]
mod tests {
    use super::declarations;

    #[test]
    fn lists_top_level_types_with_their_line_and_entry_point() {
        let found =
            declarations("package a.b;\n\nclass App {\n  class Inner {}\n  static void main(String[] x) {}\n}\n");

        assert_eq!(found.len(), 1);
        assert_eq!(found[0][0], "a.b.App");
        assert_eq!(found[0][1]["line"], 3);
        assert_eq!(found[0][1]["entryPoint"], true);
    }
}
