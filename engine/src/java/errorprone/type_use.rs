//! Type-use annotations as javac prints them: in a type tree (`Pretty`, the name as written, `@A(value = "x")`) and
//! in a type (`Type.toString`, the full name, `@a.A("x")`, only the values written, constants folded).
use super::Context;
use super::inject_checks::annotation_class;
use crate::engine::source::{children, named_children};
use crate::java::types::model::{Type, flag, target};
use tree_sitter::Node;

fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "annotation" | "marker_annotation")
}

/// The annotations among a node's children, in order.
pub fn annotations_in(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|part| is_annotation(*part))
        .collect()
}

fn squeezed(context: &Context, node: Node) -> String {
    context.text(node).split_whitespace().collect()
}

/// The values of an annotation as written: `(name, value)`, `value` for a single unnamed one.
pub fn argument_pairs<'t>(context: &Context, annotation: Node<'t>) -> Vec<(String, Node<'t>)> {
    let Some(arguments) = annotation.child_by_field_name("arguments") else {
        return Vec::new();
    };
    named_children(arguments)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .filter_map(|part| match part.kind() {
            "element_value_pair" => Some((
                context.text(part.child_by_field_name("key")?).to_string(),
                part.child_by_field_name("value")?,
            )),
            _ => Some(("value".to_string(), part)),
        })
        .collect()
}

/// An annotation as javac's tree printer shows it.
pub fn tree_annotation(context: &Context, annotation: Node) -> String {
    let name = annotation
        .child_by_field_name("name")
        .map(|name| squeezed(context, name))
        .unwrap_or_default();
    let given = argument_pairs(context, annotation);
    if given.is_empty() {
        return format!("@{name}");
    }
    let shown: Vec<String> = given
        .iter()
        .map(|(key, value)| format!("{key} = {}", tree_value(context, *value)))
        .collect();
    format!("@{name}({})", shown.join(", "))
}

fn tree_value(context: &Context, value: Node) -> String {
    match value.kind() {
        "annotation" | "marker_annotation" => tree_annotation(context, value),
        "element_value_array_initializer" => {
            let parts: Vec<String> = named_children(value)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .map(|part| tree_value(context, part))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        "unary_expression" => {
            let operator = value
                .child_by_field_name("operator")
                .map(|operator| context.text(operator))
                .unwrap_or_default();
            let operand = value
                .child_by_field_name("operand")
                .map(|operand| tree_value(context, operand))
                .unwrap_or_default();
            format!("{operator}{operand}")
        }
        "binary_expression" => {
            let side = |field: &str| {
                value
                    .child_by_field_name(field)
                    .map(|part| tree_value(context, part))
                    .unwrap_or_default()
            };
            let operator = value
                .child_by_field_name("operator")
                .map(|operator| context.text(operator))
                .unwrap_or_default();
            format!("{} {operator} {}", side("left"), side("right"))
        }
        "parenthesized_expression" => format!(
            "({})",
            named_children(value)
                .first()
                .map(|inner| tree_value(context, *inner))
                .unwrap_or_default()
        ),
        kind if kind.ends_with("integer_literal") => {
            integer(context.text(value)).unwrap_or_else(|| squeezed(context, value))
        }
        "string_literal" | "character_literal" => context.text(value).to_string(),
        _ => squeezed(context, value),
    }
}

/// An integer literal's value as javac keeps it, and whether it is a long.
fn integer_value(written: &str) -> Option<(i64, bool)> {
    let digits: String = written.chars().filter(|part| *part != '_').collect();
    let (digits, long) = match digits.strip_suffix(['l', 'L']) {
        Some(rest) => (rest.to_string(), true),
        None => (digits, false),
    };
    let lower = digits.to_ascii_lowercase();
    let value = if let Some(hex) = lower.strip_prefix("0x") {
        u64::from_str_radix(hex, 16).ok()?
    } else if let Some(binary) = lower.strip_prefix("0b") {
        u64::from_str_radix(binary, 2).ok()?
    } else if lower.len() > 1 && lower.starts_with('0') {
        u64::from_str_radix(&lower[1..], 8).ok()?
    } else {
        lower.parse().ok()?
    };
    Some(if long {
        (value as i64, true)
    } else {
        (i64::from(value as u32 as i32), false)
    })
}

fn shown_integer((value, long): (i64, bool)) -> String {
    if long { format!("{value}L") } else { value.to_string() }
}

/// An integer literal in decimal, with `L` for a long.
fn integer(written: &str) -> Option<String> {
    integer_value(written).map(shown_integer)
}

/// An annotation as a type's text shows it; `None` when a value is not one the engine can print.
pub fn type_annotation(context: &Context, annotation: Node) -> Option<String> {
    let class = annotation_class(context, annotation)?;
    let given = argument_pairs(context, annotation);
    if given.is_empty() {
        return Some(format!("@{class}"));
    }
    let info = context.resolver.index.get(&class);
    let mut shown = Vec::new();
    for (key, value) in &given {
        let returns = info
            .and_then(|info| info.methods.iter().find(|method| method.name == *key))
            .map(|method| &method.returns);
        let array = returns.is_some_and(|returns| matches!(returns, Type::Array(_)));
        let element = match returns {
            Some(Type::Array(inner)) => Some(&**inner),
            other => other,
        };
        let mut text = attribute(context, *value, element)?;
        if array && value.kind() != "element_value_array_initializer" {
            text = format!("{{{text}}}");
        }
        shown.push(if given.len() > 1 || key != "value" {
            format!("{key}={text}")
        } else {
            text
        });
    }
    Some(format!("@{class}({})", shown.join(", ")))
}

/// A value as a type's text shows it, for a member of type `member`; `None` when the engine cannot print it the way
/// javac does (constant expressions, escapes, non-ASCII text, and numbers other than `int` and `long`).
fn attribute(context: &Context, value: Node, member: Option<&Type>) -> Option<String> {
    let numeric = match member {
        Some(Type::Primitive(name)) => Some(*name),
        _ => None,
    };
    if matches!(numeric, Some("byte" | "short" | "char" | "float" | "double")) {
        return None;
    }
    let as_member = |(number, long): (i64, bool)| shown_integer((number, long || numeric == Some("long")));
    match value.kind() {
        "annotation" | "marker_annotation" => type_annotation(context, value),
        "element_value_array_initializer" => {
            let parts: Option<Vec<String>> = named_children(value)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .map(|part| attribute(context, part, member))
                .collect();
            Some(format!("{{{}}}", parts?.join(", ")))
        }
        "unary_expression"
            if value
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "-") =>
        {
            let operand = value
                .child_by_field_name("operand")
                .filter(|operand| operand.kind().ends_with("integer_literal"))?;
            let (number, long) = integer_value(context.text(operand))?;
            let long = long || numeric == Some("long");
            Some(as_member((
                if long {
                    number.wrapping_neg()
                } else {
                    i64::from((number as i32).wrapping_neg())
                },
                long,
            )))
        }
        kind if kind.ends_with("integer_literal") => integer_value(context.text(value)).map(as_member),
        "string_literal" | "character_literal"
            if context.text(value).chars().all(|part| part.is_ascii() && part != '\\') =>
        {
            Some(context.text(value).to_string())
        }
        "true" | "false" => Some(context.text(value).to_string()),
        "class_literal" => {
            let written = value
                .named_child(0)
                .filter(|written| matches!(written.kind(), "type_identifier" | "scoped_type_identifier"))?;
            let name = context.resolver.class_name(value, &squeezed(context, written))?;
            Some(format!("{name}.class"))
        }
        "field_access" => {
            let object = value.child_by_field_name("object")?;
            let class = context.resolver.class_name(value, &squeezed(context, object))?;
            let name = context.text(value.child_by_field_name("field")?);
            let info = context
                .resolver
                .index
                .get(&class)
                .filter(|info| info.flags & flag::ENUM != 0)?;
            let constant = info
                .fields
                .iter()
                .any(|field| field.name == name && field.kind.name() == class);
            constant.then(|| name.to_string())
        }
        _ => None,
    }
}

/// Whether an annotation written among a declaration's modifiers also annotates the declared type.
pub fn annotates_type(context: &Context, annotation: Node) -> Option<bool> {
    let class = annotation_class(context, annotation)?;
    let info = context.resolver.index.get(&class)?;
    Some(info.targets.is_some_and(|bits| bits & target::bit("TYPE_USE") != 0))
}

/// The annotations before each pair of brackets of a `dimensions` node, outermost first, as the tree printer shows
/// them.
pub fn tree_dimensions(context: &Context, dimensions: Node) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    let mut pending = Vec::new();
    for part in children(dimensions) {
        if is_annotation(part) {
            pending.push(tree_annotation(context, part));
        } else if part.kind() == "[" {
            found.push(std::mem::take(&mut pending));
        }
    }
    found
}

/// The text the tree printer gives a pair of brackets with these annotations.
pub fn tree_brackets(annotations: &[String]) -> String {
    if annotations.is_empty() {
        return "[]".to_string();
    }
    format!(" {} []", annotations.join(" "))
}

fn names_class(node: Node) -> bool {
    match node.kind() {
        "array_type" => node.child_by_field_name("element").is_some_and(names_class),
        "generic_type" | "type_identifier" | "scoped_type_identifier" => true,
        kind => kind.ends_with("comment"),
    }
}

fn before_question(node: Node) -> bool {
    let question = children(node)
        .into_iter()
        .find(|part| part.kind() == "?")
        .map_or(usize::MAX, |part| part.start_byte());
    annotations_in(node)
        .iter()
        .any(|annotation| annotation.start_byte() < question)
}

/// Whether the type's text can be printed as javac prints it: every type-use annotation in the type, its brackets
/// and the declaration's modifiers has values the engine prints, no wildcard is annotated, and modifier type-use
/// annotations land on a class named by its simple name.
pub fn printable_type(context: &Context, declaration: Node, kind: Node, extra: Option<Node>) -> bool {
    let mut stack = vec![kind];
    stack.extend(extra);
    while let Some(node) = stack.pop() {
        if is_annotation(node) {
            if type_annotation(context, node).is_none() {
                return false;
            }
            continue;
        }
        if node.kind() == "wildcard" && before_question(node) {
            return false;
        }
        if node.kind() == "annotated_type"
            && !named_children(node)
                .into_iter()
                .filter(|part| !is_annotation(*part))
                .all(names_class)
        {
            return false;
        }
        stack.extend(named_children(node));
    }
    let marks: Vec<Node> = super::inject_checks::annotations_of(declaration)
        .into_iter()
        .filter(|annotation| annotates_type(context, *annotation) == Some(true))
        .collect();
    if marks.is_empty() {
        return true;
    }
    if marks
        .iter()
        .any(|annotation| type_annotation(context, *annotation).is_none())
    {
        return false;
    }
    let mut element = kind;
    while element.kind() == "array_type" {
        let Some(inner) = element.child_by_field_name("element") else {
            return false;
        };
        element = inner;
    }
    if element.kind() == "generic_type" {
        let Some(base) = element.named_child(0) else {
            return false;
        };
        element = base;
    }
    element.kind() == "type_identifier"
        && matches!(context.resolver.symbolic().type_node(element), Some(Type::Class(..)))
}
