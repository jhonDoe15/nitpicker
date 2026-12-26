use super::Source;
use super::tokens::{Token, lex};
use std::fmt::Write as _;

const KEYWORDS: &[&str] = &[
    "return",
    "new",
    "if",
    "else",
    "for",
    "while",
    "const",
    "let",
    "var",
    "typeof",
    "instanceof",
    "in",
    "of",
    "this",
    "true",
    "false",
    "null",
    "undefined",
    "await",
    "yield",
    "as",
    "is",
    "final",
    "mut",
    "self",
    "match",
    "super",
    "int",
    "long",
    "double",
    "float",
    "boolean",
    "char",
    "byte",
    "short",
    "void",
    "switch",
    "case",
    "throw",
    "try",
    "catch",
    "break",
    "continue",
    "move",
    "ref",
    "Self",
    "do",
    "default",
    "finally",
    "delete",
    "crate",
];

const JAVA: &[&str] = &[
    "String",
    "Object",
    "Integer",
    "Long",
    "Double",
    "Float",
    "Boolean",
    "Character",
    "Byte",
    "Short",
    "Number",
    "Math",
    "StrictMath",
    "System",
    "Thread",
    "Class",
    "Enum",
    "Record",
    "Iterable",
    "Comparable",
    "Runnable",
    "AutoCloseable",
    "CharSequence",
    "StringBuilder",
    "StringBuffer",
    "Exception",
    "RuntimeException",
    "Error",
    "Throwable",
    "IllegalArgumentException",
    "IllegalStateException",
    "NullPointerException",
    "UnsupportedOperationException",
    "IndexOutOfBoundsException",
    "ArithmeticException",
    "NumberFormatException",
    "ClassCastException",
    "InterruptedException",
    "CloneNotSupportedException",
    "Override",
    "Deprecated",
    "SuppressWarnings",
    "FunctionalInterface",
    "SafeVarargs",
    "Void",
];

const RUST: &[&str] = &[
    "std", "core", "alloc", "Some", "None", "Ok", "Err", "Vec", "String", "Option", "Result", "Box", "i8", "i16",
    "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32", "f64", "bool", "char", "str",
];

pub fn fallback(source: &Source, unit: &str) -> Option<String> {
    match source.language {
        "java" => {
            let path = unit.split('(').next().unwrap_or_default();
            let owner = path.rsplit_once('.').map_or("", |(owner, _)| owner);
            Some(
                [source.space.as_str(), owner]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("."),
            )
        }
        "rust" => Some(source.space.clone()),
        _ => None,
    }
}

fn builtin(language: &str, name: &str) -> bool {
    KEYWORDS.contains(&name)
        || name == "_"
        || name.starts_with(|letter: char| letter.is_ascii_digit())
        || match language {
            "java" => JAVA.contains(&name),
            "rust" => RUST.contains(&name),
            _ => false,
        }
}

pub fn origin(source: &Source, scope: Option<&str>, name: &str) -> Option<String> {
    if builtin(source.language, name) {
        return None;
    }
    if let Some(found) = source.origins.get(name) {
        return Some(found.clone());
    }
    let joint = if source.language == "rust" { "::" } else { "." };
    scope.map(|scope| format!("{scope}{joint}{name}"))
}

pub fn path(source: &Source, scope: Option<&str>, written: &str) -> Option<String> {
    let Some((first, rest)) = written.split_once("::") else {
        return origin(source, scope, written);
    };
    let module = source.space.as_str();
    match first {
        "self" => Some(format!("{module}::{rest}")),
        "super" => Some(format!(
            "{}::{rest}",
            module.rsplit_once("::").map_or(module, |(parent, _)| parent)
        )),
        "crate" => Some(format!("{}::{rest}", module.split("::").next().unwrap_or_default())),
        _ => origin(source, scope, first).map(|found| format!("{found}::{rest}")),
    }
}

pub fn member(source: &Source, name: &str) -> Option<String> {
    source.members.contains(name).then(|| format!("{name}@{}", source.file))
}

pub fn qualified(source: &Source, scope: Option<&str>, written: &str) -> String {
    let tokens = lex(written, source.language != "rust");
    let mut found = String::new();
    for (at, token) in tokens.iter().enumerate() {
        let after = |mark: &str| at > 0 && matches!(tokens.get(at - 1), Some(Token::Mark(one)) if *one == mark);
        let doubled = at > 1 && matches!(tokens.get(at - 2), Some(Token::Mark(":")));
        let rooted = source.language == "rust" && !(after(":") && doubled);
        match token {
            Token::Word(name @ ("crate" | "super" | "self")) if rooted => {
                let module = scope.unwrap_or_default();
                found.push_str(&match *name {
                    "crate" => module.split("::").next().unwrap_or_default().to_string(),
                    "super" => module
                        .rsplit_once("::")
                        .map_or(module, |(parent, _)| parent)
                        .to_string(),
                    _ => module.to_string(),
                });
            }
            Token::Word(name) if !after(".") && !(after(":") && doubled) && !after("'") => {
                let globbed =
                    source.unresolved && name.starts_with(char::is_uppercase) && !builtin(source.language, name);
                match source.origins.get(*name) {
                    Some(origin) => found.push_str(origin),
                    None => match scope.filter(|_| globbed) {
                        Some(scope) => {
                            let _ = write!(found, "{scope}?{name}");
                        }
                        None => found.push_str(name),
                    },
                }
            }
            Token::Word(text) | Token::Quoted(text) | Token::Mark(text) => found.push_str(text),
        }
        found.push(' ');
    }
    found
}
