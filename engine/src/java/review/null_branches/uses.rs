//! The first use of a variable that fails when it is null.
use super::is_assignment;
use crate::java::review::source::{At, Source, Span};
use crate::java::tokens::Kind;

/// The first mention of `name` when it fails for null; none when a check or an assignment comes first.
pub fn first(source: &Source, span: Span, name: &str, called: &[&str]) -> Option<At> {
    (span.from..span.to)
        .filter(|index| source.text(*index) == name)
        .filter(|index| source.text(index - 1) != "." || source.text(index - 2) == "this")
        .find(|index| is_settled(source, *index) || fails_for_null(source, *index, called))
        .filter(|index| !is_settled(source, *index))
}

fn is_settled(source: &Source, index: At) -> bool {
    let is_check = |text| matches!(text, "==" | "!=" | "===" | "!==");
    let after = source.text(index + 1);
    is_assignment(after) || is_check(after) || is_check(source.text(index - 1)) || matches!(after, "instanceof" | "is")
}

fn fails_for_null(source: &Source, index: At, called: &[&str]) -> bool {
    is_dereferenced(source, index)
        || is_iterated(source, index)
        || is_arithmetic(source, index - 1, index - 2)
        || is_arithmetic(source, index + 1, index + 2)
        || is_passed(source, index, called)
}

fn is_dereferenced(source: &Source, index: At) -> bool {
    match source.text(index + 1) {
        "." => !(source.kotlin && takes_null(source.text(index + 2))),
        "[" => true,
        "!!" => source.kotlin,
        _ => false,
    }
}

/// The Kotlin extensions that a null receiver may be passed to.
fn takes_null(text: &str) -> bool {
    matches!(
        text,
        "orEmpty"
            | "isNullOrEmpty"
            | "isNullOrBlank"
            | "toString"
            | "hashCode"
            | "equals"
            | "let"
            | "also"
            | "run"
            | "takeIf"
            | "takeUnless"
    )
}

fn is_iterated(source: &Source, index: At) -> bool {
    let open = source.opener(index);
    source.text(index - 1) == ":" && source.text(open) == "(" && source.text(open - 1) == "for"
}

/// Whether an operator that unboxes stands at `side`; a `+` needs a number at `other`.
fn is_arithmetic(source: &Source, side: At, other: At) -> bool {
    match source.text(side) {
        "-" | "*" | "/" | "%" | "<" | ">" | "<=" | ">=" | "++" | "--" => true,
        "+" => source.is(other, Kind::Number),
        _ => false,
    }
}

/// Whether the variable alone is an argument of a null check, or of a method that the null branch calls too.
fn is_passed(source: &Source, index: At, called: &[&str]) -> bool {
    let open = source.opener(index);
    let callee = source.text(open - 1);
    matches!(source.text(index - 1), "(" | ",")
        && matches!(source.text(index + 1), ")" | ",")
        && source.text(open) == "("
        && source.is_name(open - 1)
        && (matches!(callee, "requireNonNull" | "requireNotNull" | "checkNotNull") || called.contains(&callee))
}
