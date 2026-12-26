use super::Source;
use super::tokens::{Token, lex};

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

/// What stands before a name.
#[derive(Clone, Copy, PartialEq)]
enum Joint {
    Path,
    Member,
    Lifetime,
    Other,
}

fn joint(tokens: &[Token], at: usize) -> Joint {
    match &tokens[..at] {
        [.., Token::Mark(":"), Token::Mark(":")] => Joint::Path,
        [.., Token::Mark(".")] => Joint::Member,
        [.., Token::Mark("'")] => Joint::Lifetime,
        _ => Joint::Other,
    }
}

/// The module that `crate`, `super` or `self` means in a module.
fn module(scope: &str, name: &str) -> String {
    let module = match name {
        "crate" => scope.split("::").next().unwrap_or_default(),
        "super" => scope.rsplit_once("::").map_or(scope, |(parent, _)| parent),
        _ => scope,
    };
    module.to_string()
}

/// A name with where it comes from, or the scope it may come from when an import brings in names unseen.
fn meant(source: &Source, scope: Option<&str>, name: &str) -> String {
    if let Some(origin) = source.origins.get(name) {
        return origin.clone();
    }
    let globbed = source.unresolved && name.starts_with(char::is_uppercase) && !builtin(source.language, name);
    match scope.filter(|_| globbed) {
        Some(scope) => format!("{scope}?{name}"),
        None => name.to_string(),
    }
}

pub fn qualified(source: &Source, scope: Option<&str>, written: &str) -> String {
    let rust = source.language == "rust";
    let tokens = lex(written, !rust);
    let mut found = String::new();
    for (at, token) in tokens.iter().enumerate() {
        let joint = joint(&tokens, at);
        match token {
            Token::Word(name @ ("crate" | "super" | "self")) if rust && joint != Joint::Path => {
                found.push_str(&module(scope.unwrap_or_default(), name));
            }
            Token::Word(name) if joint == Joint::Other => found.push_str(&meant(source, scope, name)),
            Token::Word(text) | Token::Quoted(text) | Token::Mark(text) => found.push_str(text),
        }
        found.push(' ');
    }
    found
}
