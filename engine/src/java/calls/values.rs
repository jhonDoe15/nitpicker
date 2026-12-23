use super::sites::Site;
use crate::context::calls::Argument;
use crate::engine::source::named_children;
use crate::java::fields::Fields;
use crate::java::types::constant::Constant;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

pub fn listed(arguments: Node) -> Vec<Node> {
    named_children(arguments).into_iter().filter(|part| !part.kind().ends_with("comment")).collect()
}

const LITERALS: &[&str] = &[
    "true",
    "false",
    "null_literal",
    "string_literal",
    "character_literal",
    "class_literal",
    "decimal_integer_literal",
    "hex_integer_literal",
    "octal_integer_literal",
    "binary_integer_literal",
    "decimal_floating_point_literal",
    "hex_floating_point_literal",
];

fn number(value: Constant) -> String {
    match value {
        Constant::Int(it) => it.to_string(),
        Constant::Long(it) => format!("{it}L"),
        Constant::Float(it) => format!("{it:?}f"),
        Constant::Double(it) => format!("{it:?}"),
        Constant::Char(it) => format!("'{}'", char::from_u32(u32::from(it)).unwrap_or('?').escape_default()),
        Constant::Bool(it) => it.to_string(),
    }
}

fn enum_constant(site: &Site, expression: Node) -> Option<String> {
    let text = site.unit.file.text_of(expression);
    let last = match expression.kind() {
        "field_access" => site.unit.file.text_of(expression.field("field")?),
        "identifier" => text,
        _ => return None,
    };
    let owner = site.resolver.type_of(expression)?.name();
    let info = site.project.index.get(&owner)?;
    let field = info.fields.iter().find(|field| field.name == last)?;
    info.enum_constants?;
    (field.kind.name() == owner).then(|| {
        let simple = owner.rsplit('.').next().unwrap_or_default();
        format!("{simple}.{last}")
    })
}

pub fn constant(site: &Site, expression: Node) -> Option<String> {
    let expression = unwrap(expression);
    if LITERALS.contains(&expression.kind()) {
        return Some(site.unit.file.text_of(expression).to_string());
    }
    if let Some(text) = site.resolver.constant_string(expression) {
        return Some(format!("{text:?}"));
    }
    if let Some(value) = site.resolver.constant_boolean(expression) {
        return Some(value.to_string());
    }
    if let Some(value) = site.resolver.constant_number(expression) {
        return Some(number(value));
    }
    enum_constant(site, expression)
}

fn derived(site: &Site, expression: Node, others: &[Node]) -> Option<Argument> {
    let text = |node: Node| site.unit.file.text_of(node).to_string();
    let mut current = unwrap(expression);
    let mut path = Vec::new();
    loop {
        let (next, step) = match current.kind() {
            "field_access" => (current.field("object")?, text(current.field("field")?)),
            "method_invocation" if listed(current.field("arguments")?).is_empty() => {
                (current.field("object")?, format!("{}()", text(current.field("name")?)))
            }
            _ => break,
        };
        path.push(step);
        current = unwrap(next);
    }
    if current.kind() != "identifier" || path.is_empty() {
        return None;
    }
    let from = others.iter().position(|other| other.kind() == "identifier" && text(*other) == text(current))?;
    path.reverse();
    Some(Argument::Derived { from, path })
}

pub fn arguments(site: &Site, list: Node) -> Vec<Argument> {
    let all = listed(list);
    all.iter()
        .map(|argument| match constant(site, *argument) {
            Some(value) => Argument::Constant { value },
            None => derived(site, *argument, &all).unwrap_or(Argument::Opaque),
        })
        .collect()
}
