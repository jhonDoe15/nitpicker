//! The methods of a Java type, those without a body too.
use super::declarations::{is_modifier, is_no_type};
use crate::java::review::source::{At, Source, Span, index_of};
use crate::java::tokens::{Kind, Token};

pub struct Method<'a> {
    pub name: &'a str,
    pub open: At,
    /// Empty for a method without one.
    pub body: Span,
    pub params: Vec<&'a str>,
    /// Without modifiers, annotations and its own type parameters.
    pub returns: String,
    pub annotations: Vec<&'a str>,
    pub varargs: bool,
}

/// The tokens of a declaration before the name.
fn header(source: &Source, name: At) -> Span {
    let mut from = name;
    while from > 0 && !matches!(source.text(from - 1), ";" | "{" | "}") {
        from -= 1;
    }
    Span::new(from, name)
}

fn annotations<'a>(header: &[Token<'a>]) -> Vec<&'a str> {
    header
        .windows(2)
        .filter(|pair| pair[0].text == "@" && pair[1].kind == Kind::Identifier)
        .map(|pair| pair[1].text)
        .collect()
}

fn return_type(header: &[Token]) -> String {
    let mut depth = 0;
    let mut kept = Vec::new();
    for (at, token) in header.iter().enumerate() {
        let annotated = at > 0 && header[at - 1].text == "@";
        let skipped = annotated || depth > 0 || matches!(token.text, "@" | "(" | ")") || is_modifier(token.text);
        depth += match token.text {
            "(" => 1,
            ")" => -1,
            _ => 0,
        };
        if !skipped {
            kept.push(token.text);
        }
    }
    let generic = kept
        .iter()
        .position(|text| *text == ">")
        .filter(|_| kept.first() == Some(&"<"));
    kept[generic.map_or(0, |end| end + 1)..].concat()
}

fn method<'a>(source: &Source<'a>, open: At, body: Span, params: Vec<&'a str>) -> Option<Method<'a>> {
    let header = source.slice(header(source, open - 1));
    let returns = return_type(header);
    (!returns.is_empty()).then(|| Method {
        name: source.text(open - 1),
        open,
        body,
        params,
        returns,
        annotations: annotations(header),
        varargs: source.has_text(Span::new(open, source.partner(open)), |text| text == "..."),
    })
}

fn ends_type(source: &Source, index: At) -> bool {
    let text = source.text(index);
    (source.is_name(index) && !is_no_type(text)) || matches!(text, ">" | "]")
}

/// Whether the name at `index` is a method that ends in a `;` instead of a body.
fn has_no_body(source: &Source, index: At) -> bool {
    let close = source.partner(index + 1);
    source.text(index + 1) == "("
        && close > 0
        && source.is_name(index)
        && ends_type(source, index - 1)
        && source
            .find(close + 1, |text| matches!(text, "{" | ";"))
            .is_some_and(|end| source.text(end) == ";")
        && !source.has_text(header(source, index), |text| matches!(text, "=" | "new"))
}

fn without_body<'a>(source: &Source<'a>, index: At) -> Option<Method<'a>> {
    let close = source.partner(index + 1);
    let params = source
        .split(Span::new(index + 2, close))
        .into_iter()
        .map(|part| source.text(part.to - 1))
        .collect();
    method(source, index + 1, Span::new(close + 1, close + 1), params)
}

/// The methods of the type whose body opens at `open`: those with a body first.
pub fn methods_of<'a>(source: &Source<'a>, open: At) -> Vec<Method<'a>> {
    let framed = source
        .frames
        .iter()
        .filter(|frame| source.opener(frame.open - 1) == open);
    let mut found: Vec<Method> = framed
        .filter_map(|frame| {
            let params = frame.params.iter().map(|param| param.name).collect();
            method(source, frame.open, frame.body, params)
        })
        .collect();
    let members = (open + 1..source.partner(open).min(index_of(source.tokens.len())))
        .filter(|index| source.opener(*index) == open && has_no_body(source, *index));
    found.extend(members.filter_map(|index| without_body(source, index)));
    found
}
