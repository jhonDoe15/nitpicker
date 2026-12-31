//! The variables that a piece of Java declares, with the simple names of their types.
use crate::java::review::source::{At, Source, Span};

#[derive(Clone, Copy)]
pub struct Declared<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    /// Where its scope starts: its name, or for a parameter the `(` of the method.
    pub index: At,
}

pub fn is_no_type(text: &str) -> bool {
    matches!(
        text,
        "return" | "else" | "new" | "throw" | "case" | "var" | "instanceof"
    )
}

pub fn is_modifier(text: &str) -> bool {
    matches!(
        text,
        "public"
            | "protected"
            | "private"
            | "static"
            | "final"
            | "abstract"
            | "synchronized"
            | "native"
            | "default"
            | "strictfp"
    )
}

/// The `<` of the type arguments that close at `close`.
fn generic_open(source: &Source, close: At) -> At {
    let (mut at, mut depth) = (close, 0);
    while at >= 0 {
        match source.text(at) {
            "<" if depth == 1 => return at,
            ">" => depth += 1,
            "<" => depth -= 1,
            _ => {}
        }
        at -= 1;
    }
    at
}

/// The variable whose name stands at `index` after a type, and where that type starts.
fn typed<'a>(source: &Source<'a>, index: At) -> Option<(Declared<'a>, At)> {
    let last = index - 1;
    let at = if source.text(last) == ">" {
        generic_open(source, last) - 1
    } else {
        last
    };
    if !source.is_name(at) || is_no_type(source.text(at)) || index >= source.len() {
        return None;
    }
    let declared = Declared {
        name: source.text(index),
        kind: source.text(at),
        index,
    };
    Some((declared, source.chain_start(at)))
}

/// The variable declared by the name at `index`; `member` allows the modifiers of a field before its type.
pub fn declared_at<'a>(source: &Source<'a>, index: At, member: bool) -> Option<Declared<'a>> {
    if !matches!(source.text(index + 1), "=" | ";" | ":" | "," | ")") || !source.is_name(index) {
        return None;
    }
    let (declared, start) = typed(source, index)?;
    let before = source.text(start - 1);
    let annotated = source.is_name(start - 1) && source.text(start - 2) == "@";
    let bounded = matches!(before, ";" | "{" | "}" | "(" | "final" | ")");
    (bounded || annotated || (member && is_modifier(before))).then_some(declared)
}

pub fn parameters<'a>(source: &Source<'a>, open: At) -> Vec<Declared<'a>> {
    source
        .split(Span::new(open + 1, source.partner(open)))
        .into_iter()
        .filter_map(|part| typed(source, part.to - 1))
        .map(|(declared, _)| Declared {
            index: open,
            ..declared
        })
        .collect()
}

/// The parameters and the variables of a method.
pub fn declared_in<'a>(source: &Source<'a>, open: At, body: Span) -> Vec<Declared<'a>> {
    let mut found = parameters(source, open);
    found.extend((body.from..body.to).filter_map(|index| declared_at(source, index, false)));
    found
}
