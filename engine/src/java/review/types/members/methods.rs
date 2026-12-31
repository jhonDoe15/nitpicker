//! A method: its parameters, and whether its body only calls the same method of something else.
use super::first_top;
use crate::java::review::source::{At, Source, Span};
use crate::java::review::types::fields::modifiers_in;

pub struct Method<'a> {
    pub name: &'a str,
    pub params: Vec<&'a str>,
    /// The simple names of the parameter types; none for a type with arguments or an array.
    param_types: Vec<Option<&'a str>>,
    pub modifiers: Vec<&'a str>,
    /// Whether the body reads neither the parameters nor the object.
    pub self_contained: bool,
    /// The variable whose method of the same name the body calls with the same arguments.
    pub forwards_to: Option<&'a str>,
}

fn is_plain_type(text: &str) -> bool {
    matches!(
        text,
        "boolean"
            | "byte"
            | "char"
            | "short"
            | "int"
            | "long"
            | "float"
            | "double"
            | "String"
            | "Boolean"
            | "Byte"
            | "Character"
            | "Short"
            | "Integer"
            | "Long"
            | "Float"
            | "Double"
    )
}

impl Method<'_> {
    pub fn has(&self, modifier: &str) -> bool {
        self.modifiers.contains(&modifier)
    }

    /// Whether one can override the other, as far as the names of plain parameter types tell.
    pub fn is_like(&self, other: &Method) -> bool {
        self.name == other.name
            && self.params.len() == other.params.len()
            && self
                .param_types
                .iter()
                .zip(&other.param_types)
                .all(|(left, right)| match (left, right) {
                    (Some(left), Some(right)) => left == right || !is_plain_type(left) || !is_plain_type(right),
                    _ => true,
                })
    }
}

/// The inside of a `synchronized` block that is the whole body.
fn unwrapped(source: &Source, body: Span) -> Span {
    let open = body.from + 1;
    let block = source.partner(open) + 1;
    let guarded = source.text(body.from) == "synchronized"
        && source.text(open) == "("
        && source.text(block) == "{"
        && source.partner(block) == body.to - 1;
    if guarded {
        Span::new(block + 1, body.to - 1)
    } else {
        body
    }
}

fn passes_on(source: &Source, open: At, params: &[&str], end: At) -> bool {
    let close = source.partner(open);
    if source.text(open) != "(" || close != end - 2 || source.text(end - 1) != ";" {
        return false;
    }
    let arguments = source.split(Span::new(open + 1, close));
    arguments.len() == params.len()
        && arguments
            .iter()
            .zip(params)
            .all(|(argument, param)| argument.len() == 1 && source.text(argument.from) == *param)
}

fn forward_target<'a>(source: &Source<'a>, name: &str, params: &[&str], whole: Span) -> Option<&'a str> {
    let body = unwrapped(source, whole);
    let text = |index: At| if body.has(index) { source.text(index) } else { "" };
    let mut start = body.from + At::from(text(body.from) == "return");
    if text(start) == "this" {
        start += 2;
    }
    let forwards = text(start + 1) == "." && text(start + 2) == name && passes_on(source, start + 3, params, body.to);
    forwards.then(|| text(start))
}

fn is_implicit_call(source: &Source, at: At) -> bool {
    source.is_name(at)
        && source.text(at + 1) == "("
        && !matches!(
            source.text(at),
            "if" | "for" | "while" | "switch" | "catch" | "return" | "throw" | "super" | "this" | "assert" | "try"
        )
        && !matches!(source.text(at - 1), "." | "new" | "::")
}

fn depends_on_caller(source: &Source, body: Span, params: &[&str]) -> bool {
    (body.from..body.to).any(|at| {
        let text = source.text(at);
        matches!(text, "this" | "super") || params.contains(&text) || is_implicit_call(source, at)
    })
}

/// The method whose modifiers start at `from` and whose parameters open at `open`.
pub fn method_of<'a>(source: &Source<'a>, from: At, open: At) -> Method<'a> {
    let close = source.partner(open);
    let (mut params, mut param_types) = (Vec::new(), Vec::new());
    for part in source.split(Span::new(open + 1, close)) {
        let mut names = (part.from..part.to).rev().filter(|index| source.is_name(*index));
        let (Some(name), Some(kind)) = (names.next(), names.next()) else {
            continue;
        };
        params.push(source.text(name));
        let shaped = source.has_text(part, |text| matches!(text, "<" | "["));
        param_types.push((!shaped).then(|| source.text(kind)));
    }
    let after = first_top(source, close + 1, |text| matches!(text, "{" | ";"));
    let body = (source.text(after) == "{").then(|| Span::new(after + 1, source.partner(after)));
    let name = source.text(open - 1);
    Method {
        name,
        self_contained: body.is_some_and(|body| !depends_on_caller(source, body, &params)),
        forwards_to: body.and_then(|body| forward_target(source, name, &params, body)),
        modifiers: modifiers_in(source, Span::new(from, open - 1)),
        params,
        param_types,
    }
}
