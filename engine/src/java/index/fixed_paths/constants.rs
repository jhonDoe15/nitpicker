use super::callers::Callers;
use super::source::{Source, TYPES};
use crate::engine::source::{children, named_children, walk};
use crate::java::helpers::arguments;
use crate::java::helpers::has_modifier;
use tree_sitter::Node;

const LITERALS: [&str; 6] = [
    "string_literal",
    "character_literal",
    "decimal_integer_literal",
    "null_literal",
    "true",
    "false",
];
const STATIC_FINAL: u32 = 0x0018;

enum Written<'t> {
    Fixed,
    Parameter(Node<'t>, usize),
    Unknown,
}

pub fn all_fixed(callers: &Callers, source: &Source, expression: Node, given: &dyn Fn(Node, usize) -> bool) -> bool {
    let both = |parts: &[&str]| {
        parts.iter().all(|part| {
            expression
                .child_by_field_name(part)
                .is_some_and(|part| all_fixed(callers, source, part, given))
        })
    };
    match expression.kind() {
        kind if LITERALS.contains(&kind) => !children(expression)
            .iter()
            .any(|part| part.kind() == "string_interpolation"),
        "parenthesized_expression" => named_children(expression)
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"))
            .all(|part| all_fixed(callers, source, part, given)),
        "binary_expression" => both(&["left", "right"]),
        "ternary_expression" => both(&["consequence", "alternative"]),
        "identifier" => match named(source, expression) {
            Written::Fixed => true,
            Written::Parameter(method, at) => given(method, at),
            Written::Unknown => false,
        },
        "field_access" => constant_of(callers, source, expression),
        "method_invocation" => operator_setting(source, expression),
        _ => false,
    }
}

fn operator_setting(source: &Source, call: Node) -> bool {
    let on_system = call
        .child_by_field_name("object")
        .is_some_and(|object| source.text(object) == "System");
    on_system
        && matches!(source.name(call), "getProperty" | "getenv")
        && !arguments(call).is_empty()
        && arguments(call)
            .iter()
            .all(|argument| argument.kind() == "string_literal")
}

fn named<'t>(source: &Source, name: Node<'t>) -> Written<'t> {
    let text = source.text(name);
    let mut at = name;
    while let Some(above) = at.parent() {
        match above.kind() {
            "lambda_expression" if declares(source, above, text) => return Written::Unknown,
            "method_declaration" => {
                let position = source
                    .parameters(above)
                    .iter()
                    .position(|parameter| *parameter == Some(text));
                return match position {
                    Some(at) if declarations(source, above, text).len() == 1 && !assigned(source, above, text) => {
                        Written::Parameter(above, at)
                    }
                    None if !declares(source, above, text) => field(source, above, text),
                    _ => Written::Unknown,
                };
            }
            "constructor_declaration" | "field_declaration" | "static_initializer" | "block"
                if above.parent().is_some_and(|body| body.kind() == "class_body") =>
            {
                return if declares(source, above, text) && above.kind() != "field_declaration" {
                    Written::Unknown
                } else {
                    field(source, above, text)
                };
            }
            "class_body" => return Written::Unknown,
            _ => at = above,
        }
    }
    Written::Unknown
}

fn declarations<'t>(source: &Source, within: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    walk(within, |node| {
        let names = ["name", "parameters"]
            .iter()
            .filter_map(|field| node.child_by_field_name(field));
        let declared = match node.kind() {
            "variable_declarator"
            | "formal_parameter"
            | "catch_formal_parameter"
            | "resource"
            | "enhanced_for_statement"
            | "instanceof_expression" => names.into_iter().any(|part| source.text(part) == name),
            "spread_parameter" | "type_pattern" | "record_pattern_component" | "inferred_parameters" => {
                source.identifiers(node).iter().any(|part| source.text(*part) == name)
            }
            "lambda_expression" => names
                .into_iter()
                .any(|part| part.kind() == "identifier" && source.text(part) == name),
            _ => false,
        };
        if declared {
            found.push(node);
        }
    });
    found
}

fn declares(source: &Source, within: Node, name: &str) -> bool {
    !declarations(source, within, name).is_empty()
}

pub fn assigned(source: &Source, method: Node, name: &str) -> bool {
    let mut found = false;
    walk(method, |node| {
        let target = match node.kind() {
            "assignment_expression" => node.child_by_field_name("left"),
            _ => None,
        };
        found |= target.is_some_and(|target| source.identifiers(target).iter().any(|part| source.text(*part) == name));
    });
    found
}

fn field<'t>(source: &Source, member: Node, name: &str) -> Written<'t> {
    let Some(body) = member.parent() else {
        return Written::Unknown;
    };
    let declared = named_children(body)
        .into_iter()
        .filter(|part| part.kind() == "field_declaration");
    for found in declared {
        let mut cursor = found.walk();
        let declarator = found
            .children_by_field_name("declarator", &mut cursor)
            .find(|part| source.name(*part) == name);
        let Some(declarator) = declarator else { continue };
        let constant = has_modifier(found, "static") && has_modifier(found, "final");
        let literal = declarator
            .child_by_field_name("value")
            .is_some_and(|value| value.kind() == "string_literal");
        return if constant && literal {
            Written::Fixed
        } else {
            Written::Unknown
        };
    }
    Written::Unknown
}

fn hidden(source: &Source, access: Node, name: &str) -> bool {
    let mut at = access.parent();
    while let Some(above) = at {
        if ["superclass", "interfaces"]
            .iter()
            .any(|field| above.child_by_field_name(field).is_some())
        {
            return true;
        }
        at = above.parent();
    }
    let nested = TYPES.iter().flat_map(|kind| source.nodes(kind));
    let nested = nested.into_iter().any(|found| {
        source.name(found) == name && found.parent().is_some_and(|above| above.id() != source.root().id())
    });
    nested || declares(source, source.root(), name)
}

fn constant_of(callers: &Callers, source: &Source, access: Node) -> bool {
    let (Some(object), Some(field)) = (
        access.child_by_field_name("object"),
        access.child_by_field_name("field"),
    ) else {
        return false;
    };
    let kind = source.text(object);
    if !kind.starts_with(char::is_uppercase) || kind.contains('.') || hidden(source, access, kind) {
        return false;
    }
    let imported = source.nodes("import_declaration").into_iter().find_map(|import| {
        let written = source
            .text(import)
            .strip_prefix("import ")?
            .trim_end_matches(';')
            .trim();
        written
            .ends_with(&format!(".{kind}"))
            .then(|| written.replace('.', "/"))
    });
    let package = source
        .nodes("package_declaration")
        .first()
        .map_or(String::new(), |found| {
            source
                .text(*found)
                .trim_start_matches("package")
                .trim_end_matches(';')
                .trim()
                .replace('.', "/")
                + "/"
        });
    let owner = imported.unwrap_or_else(|| format!("{package}{kind}"));
    let prefix = format!("{owner}#{}:", source.text(field));
    let view = callers.view;
    let found = view.index.names.find(&owner).and_then(|owner| view.type_of(owner));
    found.is_some_and(|found| {
        found.members.iter().any(|member| {
            member.constant
                && member.access & STATIC_FINAL == STATIC_FINAL
                && view.index.names.text(member.name).starts_with(&prefix)
        })
    })
}
