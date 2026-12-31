//! Which of the methods with the name of a call it calls.
use crate::java::review::source::{At, Source, Span};
use crate::java::tokens::Kind;

fn parts(source: &Source, open: At) -> Vec<Span> {
    source.split(Span::new(open + 1, source.partner(open)))
}

fn parameter_types<'a>(source: &Source<'a>, open: At) -> Vec<Option<&'a str>> {
    parts(source, open)
        .into_iter()
        .map(|part| (part.len() >= 2 && source.is_name(part.to - 2)).then(|| source.text(part.to - 2)))
        .collect()
}

fn argument_type<'a>(source: &Source<'a>, caller: usize, argument: Span) -> Option<&'a str> {
    let token = source.token(argument.from).filter(|_| argument.len() == 1)?;
    match token.kind {
        Kind::String => return Some("String"),
        Kind::Number if token.text.bytes().all(|digit| digit.is_ascii_digit()) => return Some("int"),
        _ if matches!(token.text, "true" | "false") => return Some("boolean"),
        _ => {}
    }
    let caller = &source.frames[caller];
    let place = caller.params.iter().position(|param| param.name == token.text)?;
    parameter_types(source, caller.open).get(place).copied().flatten()
}

fn is_distinct(kind: Option<&str>) -> bool {
    matches!(kind, Some("String" | "int" | "boolean"))
}

/// The one method of `named` that the call with its `(` at `open` fits, by the number and in Java the types of its
/// arguments.
pub fn target(source: &Source, caller: usize, named: &[usize], open: At) -> Option<usize> {
    let arguments = parts(source, open);
    let mut matching = named.to_vec();
    matching.retain(|frame| source.frames[*frame].params.len() == arguments.len());
    if !source.kotlin && !matching.is_empty() {
        let types: Vec<_> = arguments
            .into_iter()
            .map(|argument| argument_type(source, caller, argument))
            .collect();
        let alone = matching.len() == 1;
        matching.retain(|frame| {
            let params = parameter_types(source, source.frames[*frame].open);
            types.iter().enumerate().all(|(place, given)| {
                let param = params.get(place).copied().flatten();
                if alone {
                    *given == param || !is_distinct(*given) || !is_distinct(param)
                } else {
                    given.is_some() && *given == param
                }
            })
        });
    }
    match matching[..] {
        [only] => Some(only),
        _ => None,
    }
}
