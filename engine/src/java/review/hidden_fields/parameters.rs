//! Parameters that have the name of an inherited field for a good reason: they carry its value.
use super::regions::Method;
use crate::java::review::source::{At, Source, Span};

/// The name read on `owner`, as in `this.name`.
pub fn member_on<'a>(source: &Source<'a>, index: At, owner: &str) -> Option<&'a str> {
    let reads = source.text(index) == owner
        && source.text(index - 1) != "."
        && source.text(index + 1) == "."
        && source.is_name(index + 2)
        && source.text(index + 3) != "(";
    reads.then(|| source.text(index + 2))
}

fn is_setter(name: &str) -> bool {
    let rest = name.strip_prefix("set").or_else(|| name.strip_prefix("with"));
    rest.is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()))
}

fn reads(source: &Source, span: Span, name: &str) -> bool {
    (span.from..span.to).any(|index| {
        source.text(index) == name && !matches!(source.text(index - 1), "." | "::") && source.text(index + 1) != "("
    })
}

fn sets_field(source: &Source, body: Span, name: &str) -> bool {
    (body.from..body.to).any(|index| {
        let value = index + 4;
        let assigned = ["this", "super"]
            .iter()
            .any(|owner| member_on(source, index, owner) == Some(name))
            && source.text(index + 3) == "=";
        assigned && {
            let mut steps = source.forward(value).map(|step| step.index);
            let end = steps.find(|at| matches!(source.text(*at), ";" | "}"));
            reads(source, Span::new(value, end.unwrap_or(source.len())), name)
        }
    })
}

fn is_passed_to_super(source: &Source, method: &Method, name: &str) -> bool {
    let body = method.frame.body;
    (body.from..body.to).any(|index| {
        let open = index + 3;
        source.text(index) == "super"
            && source.text(index + 1) == "."
            && source.text(index + 2) == method.frame.name
            && source.text(open) == "("
            && reads(source, Span::new(open + 1, source.partner(open)), name)
    })
}

/// Whether the parameter is unused or its value goes to the field.
pub fn is_expected(source: &Source, method: &Method, name: &str) -> bool {
    let body = method.frame.body;
    method.is_constructor
        || is_setter(method.frame.name)
        || !reads(source, body, name)
        || sets_field(source, body, name)
        || is_passed_to_super(source, method, name)
}
