//! Whether a name in a method is a field rather than a parameter or a local variable.
use crate::java::review::source::{At, Source, Span};

/// Whether the token before a name reads as its type.
fn is_declaration(source: &Source, before: At) -> bool {
    let text = source.text(before);
    (source.is_name(before) && !matches!(text, "return" | "else" | "new" | "throw" | "case" | "in" | "is" | "as"))
        || matches!(text, ">" | "]")
}

pub fn is_field(source: &Source, at: At) -> bool {
    if source.text(at - 1) == "." && source.text(at - 2) == "this" {
        return true;
    }
    let name = source.text(at);
    let declares = |index: At| source.text(index) == name && is_declaration(source, index - 1);
    match source.frame_at(at).map(|frame| &source.frames[frame]) {
        Some(frame) => !frame.has_param(name) && !(frame.body.from..at).any(declares),
        None => !is_declared_in_initializer(source, at, declares),
    }
}

/// Whether a block around `at`, up to the body of the type it lies in, declares the name before it.
fn is_declared_in_initializer(source: &Source, at: At, declares: impl Fn(At) -> bool) -> bool {
    let blocks: Vec<At> = source
        .openers(at)
        .take_while(|open| !opens_type_body(source, *open))
        .collect();
    (1..at).any(|index| declares(index) && blocks.contains(&source.opener(index)))
}

fn opens_type_body(source: &Source, open: At) -> bool {
    if source.text(open - 1) == ")" && source.is_creation(source.partner(open - 1)) {
        return true;
    }
    let from = (0..open)
        .rev()
        .find(|index| matches!(source.text(*index), ";" | "{" | "}"))
        .map_or(0, |index| index + 1);
    let header = Span::new(from, open);
    (header.from..header.to).any(|index| declares_type(source, index))
}

fn declares_type(source: &Source, at: At) -> bool {
    let word = source.text(at);
    if !matches!(word, "class" | "interface" | "enum" | "record" | "object") || matches!(source.text(at - 1), "." | "(")
    {
        return false;
    }
    let after = source.text(at + 1);
    (source.is_name(at + 1) && !matches!(after, "instanceof" | "in" | "is" | "as"))
        || (source.kotlin && word == "object" && matches!(after, ":" | "{"))
}
