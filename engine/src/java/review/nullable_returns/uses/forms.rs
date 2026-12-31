//! How a value is used in a way that throws when it is `null`.
use crate::java::review::source::{At, Source};
use crate::java::tokens::Kind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    /// `dereferenced`, `iterated`, `unboxed`, `switched on` or `locked on`.
    Plain(&'static str),
    /// Passed to a method or constructor that dereferences it.
    PassedTo(String),
}

pub fn is_boxed(kind: &str) -> bool {
    matches!(
        kind,
        "Integer" | "Long" | "Short" | "Byte" | "Character" | "Boolean" | "Double" | "Float"
    )
}

fn is_arithmetic(source: &Source, at: At) -> bool {
    let operates = |text: &str| matches!(text, "-" | "*" | "/" | "%" | "<" | ">" | "<=" | ">=" | "++" | "--");
    let (before, after) = (source.text(at - 1), source.text(at + 1));
    let number = |index: At| source.is(index, Kind::Number);
    operates(before)
        || operates(after)
        || (matches!(after, "==" | "!=") && number(at + 2))
        || ((before == "+" || after == "+") && (number(at - 2) || number(at + 2)))
}

fn statement(source: &Source, at: At) -> Option<Form> {
    let open = source.opener(at);
    if source.text(open) != "(" || source.text(at + 1) != ")" {
        return None;
    }
    match (source.text(at - 1), source.text(open - 1)) {
        (":", "for") => Some(Form::Plain("iterated")),
        ("(", "switch") => Some(Form::Plain("switched on")),
        ("(", "synchronized") => Some(Form::Plain("locked on")),
        _ => None,
    }
}

fn is_copying_type(name: &str) -> bool {
    matches!(
        name,
        "ArrayList"
            | "LinkedList"
            | "HashSet"
            | "LinkedHashSet"
            | "TreeSet"
            | "HashMap"
            | "LinkedHashMap"
            | "TreeMap"
            | "ArrayDeque"
            | "PriorityQueue"
            | "String"
    )
}

fn is_copying_call(name: &str) -> bool {
    matches!(name, "copyOf" | "addAll" | "putAll")
        || ["unmodifiable", "synchronized"].iter().any(|prefix| {
            name.strip_prefix(prefix).is_some_and(|rest| {
                !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            })
        })
}

/// The call that reads everything of the only argument that it is given at `at`.
fn copying(source: &Source, at: At) -> Option<Form> {
    let open = source.opener(at);
    if source.text(at - 1) != "(" || source.text(at + 1) != ")" || source.text(open) != "(" {
        return None;
    }
    let name = if source.text(open - 1) == ">" {
        (0..open - 1).rev().find(|index| source.text(*index) == "<")? - 1
    } else {
        open - 1
    };
    let callee = source.text(name);
    if source.text(name - 1) == "new" {
        return is_copying_type(callee).then(|| Form::PassedTo(format!("new {callee}(...)")));
    }
    is_copying_call(callee).then(|| Form::PassedTo(format!("{callee}(...)")))
}

/// How the variable at `at`, of type `kind`, is used.
pub fn form_at(source: &Source, at: At, kind: &str) -> Option<Form> {
    let after = source.text(at + 1);
    if after == "[" || (after == "." && source.is_name(at + 2)) {
        return Some(Form::Plain("dereferenced"));
    }
    statement(source, at)
        .or_else(|| copying(source, at))
        .or_else(|| (is_boxed(kind) && is_arithmetic(source, at)).then_some(Form::Plain("unboxed")))
}
