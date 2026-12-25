//! What a switched Java value is declared as.
use super::super::model::Over;
use super::{Source, children};
use crate::engine::source::Up;
use tree_sitter::Node;

/// `Status` for `Status`, `a.b.Status` and `Status<T>`; nothing for `var`.
fn written(source: &Source, node: Node) -> Option<Over> {
    let text = source.of(node);
    match node.kind() {
        "type_identifier" if text == "var" => None,
        "type_identifier" | "scoped_type_identifier" => Some(Over::Type(text.to_string())),
        "generic_type" => written(source, children(node).into_iter().next()?),
        _ => Some(Over::Other),
    }
}

pub fn typed(source: &Source, declaration: Node) -> Over {
    declaration
        .child_by_field_name("type")
        .and_then(|kind| written(source, kind))
        .unwrap_or_default()
}

/// The names that a variable or field declaration sets, with their values.
pub fn declarators<'t>(declaration: Node<'t>) -> Vec<(Node<'t>, Option<Node<'t>>)> {
    let mut cursor = declaration.walk();
    let each = declaration.children_by_field_name("declarator", &mut cursor);
    each.filter_map(|one| Some((one.child_by_field_name("name")?, one.child_by_field_name("value"))))
        .collect()
}

fn variable(source: &Source, declaration: Node, name: &str, depth: usize) -> Option<Over> {
    let (_, value) = declarators(declaration)
        .into_iter()
        .find(|(own, _)| source.of(*own) == name)?;
    let own = typed(source, declaration);
    Some(match (own, value) {
        (Over::Unknown, Some(value)) if depth < 4 => over(source, value, depth + 1),
        (own, _) => own,
    })
}

fn parameter(source: &Source, holder: Node, name: &str) -> Option<Over> {
    let parameters = holder.child_by_field_name("parameters")?;
    if parameters.kind() == "identifier" {
        return (source.of(parameters) == name).then_some(Over::Unknown);
    }
    children(parameters).into_iter().find_map(|each| {
        let own = if each.kind() == "identifier" {
            each
        } else {
            each.child_by_field_name("name")?
        };
        (source.of(own) == name).then(|| typed(source, each))
    })
}

/// The nearest declaration of a name around a place.
fn named(source: &Source, place: Node, name: &str, depth: usize) -> Option<Over> {
    let mut inner = place;
    while let Some(around) = inner.up() {
        let found = match around.kind() {
            "enhanced_for_statement" => {
                let own = around.child_by_field_name("name").filter(|own| source.of(*own) == name);
                own.map(|_| typed(source, around))
            }
            "class_body" | "interface_body" | "enum_body_declarations" => children(around)
                .into_iter()
                .filter(|part| part.kind() == "field_declaration")
                .find_map(|part| variable(source, part, name, depth)),
            _ => children(around)
                .into_iter()
                .take_while(|part| part.start_byte() < inner.start_byte())
                .filter(|part| part.kind() == "local_variable_declaration")
                .find_map(|part| variable(source, part, name, depth))
                .or_else(|| parameter(source, around, name)),
        };
        if found.is_some() {
            return found;
        }
        inner = around;
    }
    None
}

fn enclosing(source: &Source, place: Node) -> Over {
    let mut around = place.up();
    while let Some(node) = around {
        if node.kind().ends_with("_declaration")
            && node
                .child_by_field_name("body")
                .is_some_and(|body| body.kind() != "block")
            && let Some(name) = node.child_by_field_name("name")
        {
            return Over::Type(source.of(name).to_string());
        }
        around = node.up();
    }
    Over::Unknown
}

/// The value a member is taken from.
fn owner(source: &Source, object: Option<Node>, place: Node, depth: usize) -> Over {
    match object {
        None => enclosing(source, place),
        Some(object) if object.kind() == "this" => enclosing(source, place),
        Some(object) if object.kind() == "identifier" => {
            let name = source.of(object);
            let class = || {
                if name.starts_with(char::is_uppercase) {
                    Over::Type(name.to_string())
                } else {
                    Over::Unknown
                }
            };
            named(source, object, name, depth).unwrap_or_else(class)
        }
        Some(object) => match over(source, object, depth + 1) {
            found @ Over::Type(_) => found,
            _ => Over::Unknown,
        },
    }
}

pub fn over(source: &Source, value: Node, depth: usize) -> Over {
    if depth > 8 {
        return Over::Unknown;
    }
    match value.kind() {
        "parenthesized_expression" => children(value)
            .into_iter()
            .next()
            .map(|inner| over(source, inner, depth + 1))
            .unwrap_or_default(),
        "cast_expression" => typed(source, value),
        "identifier" => named(source, value, source.of(value), depth).unwrap_or_default(),
        "method_invocation" | "field_access" => {
            let part = if value.kind() == "field_access" {
                "field"
            } else {
                "name"
            };
            let Some(name) = value.child_by_field_name(part).map(|name| source.of(name)) else {
                return Over::Unknown;
            };
            let object = value.child_by_field_name("object");
            match object {
                Some(object) if name == "valueOf" => Over::Type(source.of(object).to_string()),
                _ => owner(source, object, value, depth).member(name),
            }
        }
        _ => Over::Unknown,
    }
}
