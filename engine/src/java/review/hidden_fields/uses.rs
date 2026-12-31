//! Whether a name on its own reads a variable, rather than naming a type, a package, a label or a constant of a `case`.
use super::declared::{declares_at, in_case_label};
use crate::java::review::source::{At, Source};
use crate::java::tokens::Kind;

fn in_annotation(source: &Source, index: At) -> bool {
    let open = source.opener(index);
    source.text(open) == "(" && {
        let mut name = open - 1;
        while source.is_name(name) && source.text(name - 1) == "." {
            name -= 2;
        }
        source.text(name - 1) == "@"
    }
}

fn is_cast_operand(text: &str) -> bool {
    matches!(text, "(" | "!" | "~" | "new" | "this" | "super")
}

fn casts_after(source: &Source, at: At) -> bool {
    let text = source.text(at);
    !source.is_name(at)
        || matches!(text, "return" | "throw" | "yield" | "case" | "assert" | "else")
        || is_cast_operand(text)
}

fn is_cast_type(source: &Source, index: At) -> bool {
    let is_operand = |at: At| {
        source
            .token(at)
            .is_some_and(|token| token.kind != Kind::Operator || is_cast_operand(token.text))
    };
    source.text(index - 1) == "("
        && source.text(index + 1) == ")"
        && casts_after(source, index - 2)
        && is_operand(index + 2)
}

/// Whether the name starts the qualified name of a type.
fn is_package(source: &Source, index: At) -> bool {
    let mut end = index;
    while source.text(end + 1) == "." && source.is_name(end + 2) {
        end += 2;
    }
    let is_type = |at: At| source.text(at).starts_with(|first: char| first.is_ascii_uppercase());
    (index + 1..=end).any(is_type)
        && (source.is_name(end + 1)
            || matches!(source.text(end + 1), "<" | "::" | "[" | "...")
            || matches!(
                source.text(index - 1),
                "new" | "instanceof" | "throws" | "extends" | "implements" | "@"
            )
            || source.text(end) == "class")
}

fn is_type(source: &Source, index: At) -> bool {
    let next = source.text(index + 1);
    (source.text(index - 1) == "<" && matches!(next, ">" | ",")) || (source.is_name(index + 1) && next != "instanceof")
}

fn is_read(source: &Source, index: At) -> bool {
    let (before, next) = (source.text(index - 1), source.text(index + 1));
    source.is_name(index)
        && !matches!(before, "." | "::" | "@" | "case" | "break" | "continue")
        && next != "("
        && !(next == ":" && matches!(before, ";" | "{" | "}"))
        && !(before == "," && in_case_label(source, index))
}

pub fn is_short_use(source: &Source, index: At) -> bool {
    is_read(source, index)
        && !declares_at(source, index)
        && !in_annotation(source, index)
        && !is_cast_type(source, index)
        && !is_type(source, index)
        && !is_package(source, index)
}
