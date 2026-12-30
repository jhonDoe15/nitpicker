//! The methods of a source file: a name before parentheses that a body follows, or a Kotlin `fun`.
use super::{At, Source, Span};

pub struct Frame<'a> {
    pub name: &'a str,
    /// The bracket that opens the parameters.
    pub open: At,
    pub body: Span,
    pub params: Vec<Param<'a>>,
}

pub struct Param<'a> {
    pub name: &'a str,
    pub default: Option<Span>,
}

impl Frame<'_> {
    pub fn has_param(&self, name: &str) -> bool {
        self.params.iter().any(|param| param.name == name)
    }
}

fn is_function_name(text: &str) -> bool {
    !matches!(
        text,
        "if" | "for"
            | "while"
            | "switch"
            | "catch"
            | "synchronized"
            | "try"
            | "return"
            | "new"
            | "throw"
            | "else"
            | "do"
            | "when"
            | "super"
            | "this"
            | "assert"
            | "case"
    )
}

pub fn frames_of<'a>(source: &Source<'a>) -> Vec<Frame<'a>> {
    (0..source.len())
        .filter_map(|index| {
            let (open, body) = if source.kotlin {
                kotlin_frame(source, index)
            } else {
                java_frame(source, index)
            }?;
            Some(Frame {
                name: source.text(open - 1),
                open,
                body,
                params: params_of(source, open),
            })
        })
        .collect()
}

/// The last method in order that holds each token: the innermost one.
pub fn frame_of_each(source: &Source) -> Vec<i32> {
    let mut inside = vec![-1; source.tokens.len()];
    for (number, frame) in source.frames.iter().enumerate() {
        let number = i32::try_from(number).expect("fewer than 2 billion methods");
        let list = Span::new(frame.open + 1, source.partner(frame.open).min(frame.body.to));
        for index in (list.from..list.to).chain(frame.body.from..frame.body.to) {
            inside[usize::try_from(index).expect("a position")] = number;
        }
    }
    inside
}

fn java_frame(source: &Source, index: At) -> Option<(At, Span)> {
    let open = index + 1;
    if source.text(open) != "(" || source.partner(open) <= 0 || !is_declared_name(source, index) {
        return None;
    }
    let body = source.find(source.partner(open) + 1, |text| matches!(text, "{" | ";" | "="))?;
    let end = source.partner(body);
    (source.text(body) == "{" && end > body).then(|| (open, Span::new(body + 1, end)))
}

fn is_declared_name(source: &Source, index: At) -> bool {
    let before = source.text(index - 1);
    (source.is_name(index - 1) || matches!(before, ">" | "]" | ")" | "}" | ";" | "{"))
        && before != "new"
        && source.is_name(index)
        && is_function_name(source.text(index))
}

fn kotlin_frame(source: &Source, index: At) -> Option<(At, Span)> {
    if source.text(index) != "fun" || source.text(index + 1) == "interface" {
        return None;
    }
    let open = source.find(index + 1, |text| text == "(")?;
    let closing = source.partner(open);
    if closing < 0 {
        return None;
    }
    let body = kotlin_body(source, closing)?;
    source.is_name(open - 1).then_some((open, body))
}

fn kotlin_body(source: &Source, close: At) -> Option<Span> {
    for step in source.forward(close + 1) {
        let index = step.index;
        match source.text(index) {
            "{" if source.partner(index) > index => return Some(Span::new(index + 1, source.partner(index))),
            "=" => return Some(Span::new(index + 1, expression_end(source, index + 1))),
            "fun" | "val" | "var" | "class" | "object" | "}" | ";" => return None,
            _ => {}
        }
    }
    None
}

fn expression_end(source: &Source, from: At) -> At {
    let mut last = from;
    for step in source.forward(from) {
        let stops = (step.index > from && source.starts_line(step.index)) || source.text(step.index) == "}";
        if !step.group && stops {
            return step.index;
        }
        last = step.end;
    }
    last
}

fn params_of<'a>(source: &Source<'a>, open: At) -> Vec<Param<'a>> {
    source
        .split(Span::new(open + 1, source.partner(open)))
        .into_iter()
        .filter_map(|part| {
            if source.kotlin {
                kotlin_param(source, part)
            } else {
                java_param(source, part)
            }
        })
        .collect()
}

fn java_param<'a>(source: &Source<'a>, part: Span) -> Option<Param<'a>> {
    let mut names = (part.from..part.to).filter(|index| source.is_name(*index));
    names.next()?;
    names.next_back().map(|index| Param {
        name: source.text(index),
        default: None,
    })
}

fn kotlin_param<'a>(source: &Source<'a>, part: Span) -> Option<Param<'a>> {
    let colon = source.top_level(part).find(|index| source.text(*index) == ":")?;
    if colon <= part.from || !source.is_name(colon - 1) {
        return None;
    }
    let assign = (colon + 1..part.to).find(|index| source.text(*index) == "=");
    Some(Param {
        name: source.text(colon - 1),
        default: assign.map(|assign| Span::new(assign + 1, part.to)),
    })
}
