//! Where an expression starts and ends, and whether its value bounds or indexes something.
use crate::java::review::source::{At, Source, Span, Step};
use crate::java::tokens::Kind;

pub fn is_comparison(text: &str) -> bool {
    matches!(text, "<" | ">" | "<=" | ">=" | "==" | "!=")
}

fn is_delimiter(text: &str) -> bool {
    matches!(
        text,
        "," | ";"
            | "{"
            | "}"
            | "("
            | ")"
            | "["
            | "]"
            | "="
            | "&&"
            | "||"
            | "?"
            | ":"
            | "->"
            | "+="
            | "-="
            | "*="
            | "/="
            | "?:"
            | "!"
            | "return"
            | "val"
            | "var"
            | "in"
            | "until"
            | "downTo"
            | ".."
            | "..<"
            | "else"
            | "case"
            | "throw"
            | "is"
    ) || is_comparison(text)
}

fn stops(source: &Source, step: &Step, extra: &[&str]) -> bool {
    let text = source.text(step.index);
    !step.group && (is_delimiter(text) || extra.contains(&text))
}

/// The operand that ends at `last`; the operators of `extra` end it too.
pub fn span_back(source: &Source, last: At, extra: &[&str]) -> Span {
    let from = source
        .backward(last)
        .take_while(|step| !stops(source, step, extra))
        .last()
        .map_or(last + 1, |step| step.end);
    Span::new(from, last + 1)
}

/// The operand that starts at `first`, on its line unless that goes on.
pub fn span_forward(source: &Source, first: At, extra: &[&str]) -> Span {
    let to = source
        .forward(first)
        .take_while(|step| {
            let new_line = !step.group && step.index > first && source.starts_line(step.index);
            !new_line && !stops(source, step, extra)
        })
        .last()
        .map_or(first, |step| step.end);
    Span::new(first, to)
}

fn is_sink_call(text: &str) -> bool {
    matches!(
        text,
        "min"
            | "max"
            | "minOf"
            | "maxOf"
            | "get"
            | "set"
            | "subList"
            | "substring"
            | "charAt"
            | "copyOf"
            | "copyOfRange"
            | "limit"
            | "skip"
            | "take"
            | "drop"
            | "repeat"
            | "allocate"
            | "ensureCapacity"
            | "setLength"
            | "sliceArray"
            | "nCopies"
            | "arrayOfNulls"
            | "ArrayList"
            | "StringBuilder"
            | "ByteArray"
            | "IntArray"
            | "CharArray"
    )
}

pub fn used_as_bound(source: &Source, span: Span) -> bool {
    let (before, after) = (source.text(span.from - 1), source.text(span.to));
    let limits = |text| is_comparison(text) || matches!(text, "until" | ".." | "..<" | "downTo");
    if limits(before) || limits(after) || (before == "[" && after == "]") {
        return true;
    }
    let open = source.opener(span.from);
    matches!(before, "(" | ",")
        && matches!(after, ")" | ",")
        && source.text(open) == "("
        && is_sink_call(source.text(open - 1))
}

/// Whether a variable is used as a bound anywhere in a span.
pub fn used_later(source: &Source, name: &str, span: Span) -> bool {
    (span.from..span.to).any(|index| {
        source.text(index) == name
            && !(source.text(index - 1) == "." && source.text(index - 2) != "this")
            && source.text(index + 1) != "="
            && used_as_bound(source, Span::new(index, index + 1))
    })
}

/// Whether a sum has a string among its operands, so that `+` joins text.
pub fn joins_text(source: &Source, span: Span) -> bool {
    let mut depth = 0;
    source.slice(span).iter().any(|token| {
        depth += match token.text {
            "(" | "[" | "{" => 1,
            ")" | "]" | "}" => -1,
            _ => 0,
        };
        depth == 0 && token.kind == Kind::String
    })
}

#[test]
fn reaches_from_an_operand_back_to_the_start_of_the_file() {
    let source = Source::read("a + b", false);
    assert_eq!(span_back(&source, 0, &[]), Span::new(0, 1));
}
