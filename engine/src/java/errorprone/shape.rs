//! Small helpers the checks of several files share: javac positions of declarations and suppression by other names.
use super::Context;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::children;
use tree_sitter::Node;

/// Where javac puts a class declaration: its keyword (after the `@` of an annotation type).
pub fn class_keyword(node: Node) -> usize {
    let keyword = children(node)
        .into_iter()
        .find(|part| matches!(part.kind(), "class" | "interface" | "enum" | "record" | "@interface"));
    keyword.map_or(node.start_byte(), |keyword| {
        keyword.start_byte() + usize::from(keyword.kind() == "@interface")
    })
}

/// Whether the node or a declaration around it suppresses any of the names.
pub fn suppressed_any(context: &Context, names: &[&str], node: Node) -> bool {
    names.iter().any(|name| context.suppressed(name, node))
}

pub fn is_class(node: Node) -> bool {
    matches!(
        node.tag(),
        "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
    )
}

/// Where javac reports a tree: the operator of a binary, the `(` of a call, the `.` of a field access and so on.
pub fn preferred(node: Node) -> usize {
    let token = |kinds: &[&str]| {
        children(node)
            .into_iter()
            .find(|part| !part.is_named() && kinds.contains(&part.kind()))
            .map(|part| part.start_byte())
    };
    let found = match node.kind() {
        "binary_expression" if folded_strings(node) => None,
        "binary_expression" | "assignment_expression" => node
            .child_by_field_name("operator")
            .map(|operator| operator.start_byte()),
        "method_invocation" => node.child_by_field_name("arguments").map(|list| list.start_byte()),
        "field_access" => token(&["."]),
        "ternary_expression" => token(&["?"]),
        "array_access" => token(&["["]),
        "instanceof_expression" => token(&["instanceof"]),
        "cast_expression" | "parenthesized_expression" => token(&["("]),
        "update_expression" => token(&["++", "--"]),
        "unary_expression" => node
            .child_by_field_name("operator")
            .map(|operator| operator.start_byte()),
        "object_creation_expression" => token(&["new"]),
        "array_creation_expression" => token(&["new"]),
        _ => None,
    };
    found.unwrap_or_else(|| node.start_byte())
}

/// The arguments of a call or a creation, without comments.
pub fn arguments(node: Node) -> Vec<Node> {
    node.child_by_field_name("arguments").map_or_default(code_children)
}

/// The expression inside any parentheses.
pub fn stripped(node: Node) -> Node {
    let mut current = node;
    while current.kind() == "parenthesized_expression" {
        match code_children(current).into_iter().next() {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

/// What `SuggestedFixes.qualifyType` writes for a class at a place: its simple name when that is visible, else the
/// shortest qualified name that is.
pub fn qualify_type(context: &Context, at: Node, qualified: &str) -> String {
    let components: Vec<&str> = qualified.split('.').collect();
    let visible = |name: &str| -> Option<String> {
        if context.resolver.is_variable(at, name) {
            return Some(name.to_string());
        }
        context.resolver.class_name(at, name)
    };
    if visible(components[components.len() - 1]).is_some_and(|found| found == qualified) {
        return components[components.len() - 1].to_string();
    }
    for (index, component) in components.iter().enumerate() {
        if !component.chars().next().is_some_and(char::is_uppercase) {
            continue;
        }
        let name = components[..=index].join(".");
        match visible(component) {
            None => return components[index..].join("."),
            Some(found) if found == name => return components[index..].join("."),
            Some(_) => {}
        }
    }
    qualified.to_string()
}

/// Whether the parser folds the node into one string literal: strings joined by `+`.
pub fn folded_strings(node: Node) -> bool {
    match node.kind() {
        "string_literal" => true,
        "binary_expression" => {
            let plus = node
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "+");
            plus && node.child_by_field_name("left").is_some_and(folded_strings)
                && node.child_by_field_name("right").is_some_and(folded_strings)
        }
        _ => false,
    }
}

/// The value of a constant string, also when it is a `final` local variable with a constant initializer.
pub fn constant_text(context: &Context, node: Node) -> Option<String> {
    if let Some(value) = context.resolver.constant_string(node) {
        return Some(value);
    }
    let name = context.text(node);
    if node.kind() != "identifier" {
        return None;
    }
    let is_final_local = |statement: &Node| {
        statement.kind() == "local_variable_declaration" && crate::java::helpers::has_modifier(*statement, "final")
    };
    let is_named = |part: &Node| {
        let written = part.child_by_field_name("name");
        part.kind() == "variable_declarator" && written.is_some_and(|written| context.text(written) == name)
    };
    let around = std::iter::successors(crate::engine::source::parent(node), |at| {
        crate::engine::source::parent(*at)
    });
    let blocks = around.filter(|holder| {
        matches!(
            holder.kind(),
            "block" | "constructor_body" | "switch_block_statement_group"
        )
    });
    let mut declared = blocks.flat_map(|holder| {
        let before = children(holder)
            .into_iter()
            .take_while(|statement| statement.start_byte() < node.start_byte());
        before.filter(is_final_local).flat_map(children).filter(is_named)
    });
    constant_text(context, declared.next()?.child_by_field_name("value")?)
}
