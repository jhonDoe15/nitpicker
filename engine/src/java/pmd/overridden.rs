use crate::java::types::model::{Method, Type};
use std::collections::HashMap;

/// A method's signature as written: each parameter's erased and generic type, its type variables and their bounds.
pub struct Written {
    pub parameters: Vec<(Option<Type>, Option<Type>)>,
    pub variables: Vec<String>,
    pub bounds: Vec<Type>,
    /// The wildcard kinds of each parameter's type arguments, from the text: the type model keeps no wildcard bounds.
    pub shapes: Vec<Vec<char>>,
}

/// The kind of each type argument in a written type, in order: `-` for `? super`, `+` for `? extends`, `*` for `?`
/// and `=` for a type.
pub fn shape(text: &str) -> Vec<char> {
    let mut found = Vec::new();
    for (at, _) in text
        .char_indices()
        .filter(|(_, character)| matches!(character, '<' | ','))
    {
        let rest = text[at + 1..].trim_start();
        let rest = rest.strip_prefix('@').map_or(rest, |marked| {
            marked
                .split_once(char::is_whitespace)
                .map_or("", |(_, after)| after.trim_start())
        });
        found.push(match rest.strip_prefix('?').map(str::trim_start) {
            Some(bound) if bound.starts_with("super") => '-',
            Some(bound) if bound.starts_with("extends") => '+',
            Some(_) => '*',
            None => '=',
        });
    }
    found
}

/// The top-level parts of a comma separated list of types.
fn split_types(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for (at, character) in text.char_indices() {
        match character {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    if !text.is_empty() {
        parts.push(&text[start..]);
    }
    parts
}

/// The text of an inherited parameter type with the class variables of its declaring type replaced through `map`;
/// `None` when a variable stands for a parameterized type, whose wildcards the type model does not keep.
fn substituted(text: &str, map: &HashMap<String, Type>) -> Option<String> {
    let mut out = String::new();
    let mut word = String::new();
    for character in text.chars().chain(std::iter::once(' ')) {
        if character.is_alphanumeric() || character == '_' || character == '$' {
            word.push(character);
            continue;
        }
        match map.get(&word) {
            Some(Type::Class(_, arguments)) if !arguments.is_empty() => return None,
            Some(kind) => out.push_str(&kind.erased().name()),
            None => out.push_str(&word),
        }
        word.clear();
        out.push(character);
    }
    Some(out)
}

#[derive(PartialEq, Eq)]
pub enum Fit {
    /// The same signature: parameter types alike once the type variables of both methods are paired up.
    Same,
    /// The signature equals the erasure of the inherited one, as when a raw or non-generic method overrides.
    Erased,
}

/// Whether two types are the same, a type variable of the inherited method standing for its partner. A wildcard
/// matches any wildcard whose bound the type model did not keep.
fn same_type(ours: &Type, theirs: &Type, renamed: &HashMap<&str, &str>) -> bool {
    match (ours, theirs) {
        (Type::Variable(written), Type::Variable(variable)) => {
            renamed.get(variable.as_str()).copied().unwrap_or(variable) == written
        }
        (Type::Class(name, arguments), Type::Class(other, given)) => {
            name == other
                && arguments.len() == given.len()
                && arguments
                    .iter()
                    .zip(given)
                    .all(|(ours, theirs)| same_type(ours, theirs, renamed))
        }
        (Type::Array(ours), Type::Array(theirs)) => same_type(ours, theirs, renamed),
        (Type::Bounded(lower, ours), Type::Bounded(other, theirs)) => {
            lower == other && same_type(ours, theirs, renamed)
        }
        (Type::Wildcard | Type::Bounded(..), Type::Wildcard | Type::Bounded(..)) => true,
        _ => ours == theirs,
    }
}

/// The erasure of an inherited parameter type: a type variable of the inherited method becomes its bound, one of
/// the overriding class its bound there, any other the erasure the class file gives.
fn erasure(theirs: &Type, declared: &Type, method: &Method, class_bounds: &HashMap<String, Type>) -> Type {
    match (theirs, declared) {
        (Type::Variable(variable), _) => {
            let own = method
                .type_parameters
                .iter()
                .position(|name| name == variable)
                .and_then(|at| method.type_bounds.get(at));
            own.or_else(|| class_bounds.get(variable))
                .map_or_else(|| declared.erased(), Type::erased)
        }
        (Type::Array(element), Type::Array(declared)) => {
            Type::Array(Box::new(erasure(element, declared, method, class_bounds)))
        }
        _ => theirs.erased(),
    }
}

/// How a method written in a class fits an inherited one, its class variables replaced through `map`: JLS 8.4.2
/// subsignatures. A parameter whose type the model cannot read fits any.
pub fn fit(
    written: &Written,
    known: &Method,
    map: &HashMap<String, Type>,
    class_bounds: &HashMap<String, Type>,
) -> Option<Fit> {
    let theirs: Vec<Type> = known
        .generic_parameters
        .iter()
        .map(|parameter| parameter.substitute(map))
        .collect();
    if theirs.len() != written.parameters.len() {
        return None;
    }
    if known.type_parameters.len() == written.variables.len() {
        let renamed: HashMap<&str, &str> = known
            .type_parameters
            .iter()
            .map(String::as_str)
            .zip(written.variables.iter().map(String::as_str))
            .collect();
        let bounds = known.type_bounds.len() != written.bounds.len()
            || known
                .type_bounds
                .iter()
                .zip(&written.bounds)
                .all(|(theirs, ours)| theirs.erased() == ours.erased());
        let same = theirs
            .iter()
            .zip(&written.parameters)
            .all(|(theirs, (erased, generic))| {
                generic
                    .as_ref()
                    .or(erased.as_ref())
                    .is_none_or(|ours| same_type(ours, theirs, &renamed))
            });
        let shown = split_types(&known.shown);
        let shapes = shown.len() != written.shapes.len()
            || shown
                .iter()
                .zip(&written.shapes)
                .all(|(theirs, ours)| substituted(theirs, map).is_none_or(|text| shape(&text) == *ours));
        if bounds && same && shapes {
            return Some(Fit::Same);
        }
    }
    let erased = written.variables.is_empty()
        && theirs.iter().zip(&known.parameters).zip(&written.parameters).all(
            |((theirs, declared), (erased, generic))| {
                generic
                    .as_ref()
                    .or(erased.as_ref())
                    .is_none_or(|ours| *ours == erasure(theirs, declared, known, class_bounds))
            },
        );
    erased.then_some(Fit::Erased)
}
