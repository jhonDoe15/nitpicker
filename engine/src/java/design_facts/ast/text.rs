//! How a written type or name reads.
use super::{Ast, Id, Kind};
use crate::java::structure::compact;

/// `toString` without blanks.
pub(crate) fn source_text(ast: &Ast, id: Id) -> String {
    let node = ast.at(id);
    let found = compact(&ast.sources[node.unit], node.node);
    found.chars().filter(|c| !c.is_whitespace()).collect()
}

/// A type without its type arguments and annotations, and without its package when written in full.
pub(crate) fn type_text(ast: &Ast, id: Id) -> String {
    match ast.kind(id) {
        Kind::Primitive(name) | Kind::Identifier(name) => name.clone(),
        Kind::Parameterized(base, _) | Kind::Annotated(base) => type_text(ast, *base),
        Kind::ArrayType(element) => format!("{}[]", type_text(ast, *element)),
        Kind::Select(..) => match segments(ast, id) {
            Some(names) => {
                let from = names
                    .iter()
                    .take(names.len() - 1)
                    .position(|name| !name.starts_with(char::is_lowercase));
                names[from.unwrap_or(names.len() - 1)..].join(".")
            }
            None => source_text(ast, id),
        },
        _ => source_text(ast, id),
    }
}

/// A type as written, with its type arguments.
pub(crate) fn written_text(ast: &Ast, id: Id) -> String {
    match ast.kind(id) {
        Kind::Parameterized(base, arguments) => {
            let arguments: Vec<String> = arguments.iter().map(|argument| written_text(ast, *argument)).collect();
            format!("{}<{}>", written_text(ast, *base), arguments.join(","))
        }
        Kind::ArrayType(element) => format!("{}[]", written_text(ast, *element)),
        Kind::Annotated(inner) => written_text(ast, *inner),
        Kind::Select(base, name) => format!("{}.{name}", written_text(ast, *base)),
        Kind::Wildcard(None) => "?".to_string(),
        Kind::Wildcard(Some((upper, bound))) => {
            let word = if *upper { "?super" } else { "?extends" };
            format!("{word}{}", written_text(ast, *bound))
        }
        Kind::Primitive(name) | Kind::Identifier(name) => name.clone(),
        _ => source_text(ast, id),
    }
}

/// The names of a dotted type or name, or nothing when it is not a chain of identifiers.
pub(crate) fn segments(ast: &Ast, id: Id) -> Option<Vec<String>> {
    let mut found = Vec::new();
    let mut current = id;
    loop {
        match ast.kind(current) {
            Kind::Select(base, name) => {
                found.push(name.clone());
                current = *base;
                while let Kind::Parameterized(inner, _) | Kind::Annotated(inner) = ast.kind(current) {
                    current = *inner;
                }
            }
            Kind::Identifier(name) => {
                found.push(name.clone());
                found.reverse();
                return Some(found);
            }
            _ => return None,
        }
    }
}

pub(crate) fn is_this(ast: &Ast, id: Id) -> bool {
    matches!(ast.kind(id), Kind::Identifier(name) if name == "this")
}

/// The field a method body returns, as `x` or `this.x`, when that is all it does.
pub(crate) fn returned_name(ast: &Ast, body: Option<Id>) -> Option<String> {
    let Kind::Block(statements) = ast.kind(body?) else {
        return None;
    };
    let [only] = statements[..] else { return None };
    let Kind::Return(Some(value)) = ast.kind(only) else {
        return None;
    };
    match ast.kind(ast.unparen(*value)) {
        Kind::Identifier(name) => Some(name.clone()),
        Kind::Select(base, name) if is_this(ast, ast.unparen(*base)) => Some(name.clone()),
        _ => None,
    }
}
