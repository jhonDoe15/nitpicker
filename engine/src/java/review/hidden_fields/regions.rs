//! The parts of a class body that belong to the class itself, without the classes declared or created in it.
use crate::java::review::source::{At, Frame, Source, Span};
use crate::java::review::types::{Type, statement_start};

pub struct Method<'s, 'a> {
    pub frame: &'s Frame<'a>,
    pub is_constructor: bool,
    pub is_static: bool,
}

impl Method<'_, '_> {
    /// The parameters and the body.
    pub fn span(&self) -> Span {
        Span::new(self.frame.open + 1, self.frame.body.to)
    }
}

pub struct Regions<'s, 'a> {
    /// The bodies of the classes inside, in order.
    nested: Vec<Span>,
    pub methods: Vec<Method<'s, 'a>>,
}

fn type_body(source: &Source, index: At) -> Option<Span> {
    let declares = matches!(source.text(index), "class" | "interface" | "enum" | "record")
        && source.text(index - 1) != "."
        && source.is_name(index + 1)
        && (source.text(index) != "record" || matches!(source.text(index + 2), "(" | "<"));
    if !declares {
        return None;
    }
    let mut steps = source.forward(index + 2).map(|step| step.index);
    let open = steps.find(|at| matches!(source.text(*at), "{" | ";" | "}"))?;
    (source.text(open) == "{").then(|| Span::new(open + 1, source.partner(open)))
}

fn anonymous_body(source: &Source, index: At) -> Option<Span> {
    if source.text(index) != "new" {
        return None;
    }
    let arguments = source.forward(index + 1).find(|step| {
        let text = source.text(step.index);
        !source.is_name(step.index) && !matches!(text, "." | "<" | ">" | "," | "?")
    })?;
    let open = arguments.end;
    (source.text(arguments.index) == "(" && source.text(open) == "{").then(|| Span::new(open + 1, source.partner(open)))
}

fn nested_bodies(source: &Source, body: Span) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut index = body.from;
    while index < body.to {
        let span = type_body(source, index).or_else(|| anonymous_body(source, index));
        index = span.map_or(index, |span| span.to).max(index) + 1;
        spans.extend(span);
    }
    spans
}

impl<'s, 'a> Regions<'s, 'a> {
    pub fn of(source: &'s Source<'a>, class: &Type) -> Regions<'s, 'a> {
        let body = class.body;
        let nested = nested_bodies(source, body);
        let methods = source
            .frames
            .iter()
            .filter(|frame| frame.open > body.from && frame.body.to <= body.to)
            .filter(|frame| !nested.iter().any(|span| span.has(frame.open)))
            .map(|frame| Method {
                frame,
                is_constructor: frame.name == class.name,
                is_static: {
                    let start = statement_start(source, frame.open - 1);
                    source.has_text(Span::new(start, frame.open - 1), |text| text == "static")
                },
            })
            .collect();
        Regions { nested, methods }
    }

    /// The tokens of a span outside the classes in it.
    pub fn own(&self, span: Span) -> Vec<At> {
        let mut indexes = Vec::new();
        let mut index = span.from;
        let mut nested = self.nested.iter().filter(|nested| nested.to > span.from).peekable();
        while index < span.to {
            if let Some(inner) = nested.next_if(|nested| nested.has(index)) {
                index = inner.to;
            } else {
                nested.next_if(|nested| nested.to <= index);
                indexes.push(index);
                index += 1;
            }
        }
        indexes
    }

    pub fn outside_methods(&self, own: &[At]) -> Vec<At> {
        let spans: Vec<Span> = self
            .methods
            .iter()
            .map(|method| Span::new(method.frame.open - 1, method.frame.body.to))
            .collect();
        let outside = own.iter().copied();
        outside
            .filter(|index| !spans.iter().any(|span| span.has(*index)))
            .collect()
    }
}
