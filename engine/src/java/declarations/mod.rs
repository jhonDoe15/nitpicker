use std::sync::LazyLock;

use rayon::prelude::*;
use regex::{Captures, Regex};
use serde_json::{Map, Value, json};

use crate::java::doc_comments::spaced_as_javascript;

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("a valid pattern"));
    };
}

pattern!(
    LITERALS,
    concat!(
        r#""""(?s:.)*?""""#,
        r"|//[^\n]*",
        r"|/\*(?s:.)*?\*/",
        r#"|"(?:\\[^\n\r\x{2028}\x{2029}]|[^"\\\n])*""#,
        r"|'(?:\\[^\n\r\x{2028}\x{2029}]|[^'\\\n])*'",
    )
);
pattern!(PACKAGE, r"(?mR)^\s*package\s+([A-Za-z0-9_.]+)\s*(?:;|$)");
pattern!(
    DECLARATION,
    r"(?-u:\b)(?:class|interface|enum|record|object)\s+([A-Za-z_$][A-Za-z0-9_$]*)"
);
pattern!(MAIN, r"(?-u:\b)static\s+(?:final\s+)?void\s+main\s*\(");

fn blanked(source: &str) -> String {
    let mut code = source.as_bytes().to_vec();
    for found in LITERALS.find_iter(source) {
        for byte in &mut code[found.range()] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(code).expect("whole characters are blanked")
}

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
    let code = blanked(source);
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

fn read(file: &str) -> Option<(String, Value)> {
    let bytes = std::fs::read(file).ok()?;
    let source = spaced_as_javascript(&String::from_utf8_lossy(&bytes));
    Some((file.to_owned(), Value::Array(declarations(&source))))
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("java-declarations", args);
    let (mut files, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => files = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let files = crate::cli::args::lines(&arguments.required(files, "--files"));
    let out = arguments.required(out, "--out");
    let answer: Map<String, Value> = files
        .par_iter()
        .filter_map(|file| read(file))
        .collect::<Vec<_>>()
        .into_iter()
        .collect();
    crate::cli::args::write(&out, &Value::Object(answer).to_string());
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
