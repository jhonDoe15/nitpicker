//! The fields of a type, one for each name of a declaration.
use crate::java::members::angle_step;
use crate::java::review::source::{At, Source, Span};

#[derive(Clone)]
pub struct Field<'a> {
    pub name: &'a str,
    pub index: At,
    /// The last name of its type.
    pub kind: &'a str,
    /// Whether Lombok's `@Delegate` writes its forwarding methods.
    pub generated: bool,
    pub modifiers: Vec<&'a str>,
    pub array: bool,
}

impl Field<'_> {
    pub fn has(&self, modifier: &str) -> bool {
        self.modifiers.contains(&modifier)
    }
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
            | "default"
            | "synchronized"
            | "native"
            | "transient"
            | "volatile"
            | "strictfp"
            | "sealed"
    )
}

pub fn modifiers_in<'a>(source: &Source<'a>, span: Span) -> Vec<&'a str> {
    let texts = source.slice(span).iter().map(|token| token.text);
    texts.filter(|text| is_modifier(text)).collect()
}

/// The first token of the declaration or statement that `index` lies in.
pub fn statement_start(source: &Source, index: At) -> At {
    let mut start = index;
    while start > 0 && !matches!(source.text(start - 1), ";" | "{" | "}") {
        let before = start - 1;
        start = if source.text(before) == ")" {
            source.partner(before)
        } else {
            before
        };
    }
    start
}

fn type_name<'a>(source: &Source<'a>, declared: Span) -> &'a str {
    let head = (declared.from..declared.to).filter(|index| !is_modifier(source.text(*index)));
    head.take_while(|index| source.is_name(*index) || source.text(*index) == ".")
        .filter(|index| source.is_name(*index))
        .last()
        .map_or("", |index| source.text(index))
}

fn first_name_end(source: &Source, span: Span) -> At {
    let mut angle = 0;
    for index in span.from..span.to {
        let text = source.text(index);
        if angle <= 0 && matches!(text, "=" | ";" | ",") {
            return index;
        }
        angle += angle_step(text);
    }
    span.to
}

fn later_names(source: &Source, span: Span) -> Vec<At> {
    let (mut names, mut angle) = (Vec::new(), 0);
    for index in source.top_level(span) {
        let text = source.text(index);
        angle = (angle + angle_step(text)).max(0);
        if angle == 0 && text == "," && source.is_name(index + 1) {
            names.push(index + 1);
        }
    }
    names
}

pub fn fields_of<'a>(source: &Source<'a>, span: Span, generated: bool) -> Vec<Field<'a>> {
    let stop = first_name_end(source, span);
    let last = stop - 1;
    let declared = Span::new(span.from, last);
    let typed = source.has_text(declared, |text| !is_modifier(text));
    if !source.is_name(last) || !typed {
        return Vec::new();
    }
    let modifiers = modifiers_in(source, declared);
    let kind = type_name(source, declared);
    let array = source.has_text(declared, |text| text == "[");
    std::iter::once(last)
        .chain(later_names(source, Span::new(stop, span.to)))
        .map(|index| Field {
            name: source.text(index),
            index,
            kind,
            generated,
            modifiers: modifiers.clone(),
            array,
        })
        .collect()
}
