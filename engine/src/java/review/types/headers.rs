//! What a type extends and implements.
use super::Kind;
use crate::java::members::angle_step;
use crate::java::review::source::{At, Source, Span};

pub struct Header {
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
}

struct Marks {
    extends: Option<At>,
    implements: Option<At>,
    permits: Option<At>,
    /// The `{` of the body.
    open: At,
}

fn marks_of(source: &Source, keyword: At) -> Marks {
    let mut marks = Marks {
        extends: None,
        implements: None,
        permits: None,
        open: source.len(),
    };
    let mut angle = 0;
    for step in source.forward(keyword + 2) {
        let text = source.text(step.index);
        let mark = match text {
            "{" => {
                marks.open = step.index;
                return marks;
            }
            "extends" => Some(&mut marks.extends),
            "implements" => Some(&mut marks.implements),
            "permits" => Some(&mut marks.permits),
            _ => None,
        };
        if let Some(mark) = mark.filter(|_| angle == 0) {
            mark.get_or_insert(step.index);
        }
        angle += angle_step(text);
    }
    marks
}

/// The dotted name of a type without its type arguments.
fn qualified_name(source: &Source, span: Span) -> Option<String> {
    let end = (span.from..span.to)
        .find(|index| source.text(*index) == "<")
        .unwrap_or(span.to);
    let last = (span.from..end).rev().find(|index| source.is_name(*index))?;
    let mut first = last;
    while first - 2 >= span.from && source.text(first - 1) == "." {
        first -= 2;
    }
    let parts: Vec<&str> = (first..=last).step_by(2).map(|index| source.text(index)).collect();
    Some(parts.join(".")).filter(|name| !name.is_empty())
}

fn names_after(source: &Source, marks: &Marks, mark: Option<At>) -> Vec<String> {
    let Some(at) = mark else { return Vec::new() };
    let stops = [marks.implements, marks.permits, Some(marks.open)];
    let end = stops.into_iter().flatten().filter(|stop| *stop > at).min();
    source
        .split(Span::new(at + 1, end.unwrap_or(marks.open)))
        .into_iter()
        .filter_map(|part| qualified_name(source, part))
        .collect()
}

pub fn header_of(source: &Source, keyword: At, kind: Kind) -> Header {
    let marks = marks_of(source, keyword);
    let extended = names_after(source, &marks, marks.extends);
    if kind == Kind::Interface {
        return Header {
            superclass: None,
            interfaces: extended,
        };
    }
    Header {
        superclass: extended.into_iter().next(),
        interfaces: names_after(source, &marks, marks.implements),
    }
}
