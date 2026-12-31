//! Small questions about Java syntax that several rules ask.
use super::{annotation_names, class_body};
use crate::engine::source::{SourceFile, children, named_children, parent};
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

/// The expression inside any number of casts and parentheses.
pub fn uncast(mut node: Node) -> Node {
    loop {
        node = unwrap(node);
        match node.kind() {
            "cast_expression" => match node.child_by_field_name("value") {
                Some(value) => node = value,
                None => return node,
            },
            _ => return node,
        }
    }
}

/// The named members a class body declares, those of an enum after its constants; none for an anonymous class.
pub fn class_members(class: Node<'_>) -> Vec<Node<'_>> {
    let Some(body) = class.child_by_field_name("body") else {
        return Vec::new();
    };
    let mut members = Vec::new();
    for part in named_children(body) {
        if part.kind() == "enum_body_declarations" {
            members.extend(named_children(part));
        } else {
            members.push(part);
        }
    }
    members
}

pub fn is_plus(node: Node) -> bool {
    node.kind() == "binary_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|sign| sign.kind() == "+")
}

/// What `ASTHelpers.streamReceivers` walks: each receiver of a call chain, through field accesses.
pub fn receivers(call: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut current = call;
    while matches!(current.kind(), "method_invocation" | "field_access") {
        let Some(next) = current.child_by_field_name("object") else {
            break;
        };
        found.push(next);
        current = next;
    }
    found
}

/// A class instance creation with a body: its type is the anonymous class.
pub fn declares_anonymous_class(value: Node) -> bool {
    value.kind() == "object_creation_expression" && children(value).iter().any(|part| part.kind() == "class_body")
}

/// The nearest node above that is no parenthesis, and the child of it that holds the node.
pub fn used_by(node: Node) -> Option<(Node, Node)> {
    let mut child = node;
    let mut above = parent(node)?;
    while above.kind() == "parenthesized_expression" {
        child = above;
        above = parent(above)?;
    }
    Some((above, child))
}

/// A parameter's name; a varargs one keeps it in its declarator.
pub fn parameter_name(parameter: Node) -> Option<Node> {
    parameter.child_by_field_name("name").or_else(|| {
        let declarator = named_children(parameter)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")?;
        declarator.child_by_field_name("name")
    })
}

/// Every child of the body of a class, an enum, a record, an interface or an anonymous class, punctuation included.
pub fn body_children(class: Node) -> Vec<Node> {
    let Some(body) = class_body(class) else {
        return Vec::new();
    };
    let mut found = children(body);
    found.extend(
        children(body)
            .into_iter()
            .filter(|part| part.kind() == "enum_body_declarations")
            .flat_map(children),
    );
    found
}

/// The `this(…)` or `super(…)` of a constructor body. Java 25 lets statements precede it.
pub fn constructor_call(body: Node) -> Option<Node> {
    named_children(body)
        .into_iter()
        .find(|part| part.kind() == "explicit_constructor_invocation")
}

/// Whether a constructor hands over to another one of its class.
pub fn calls_this(constructor: Node) -> bool {
    constructor
        .child_by_field_name("body")
        .and_then(constructor_call)
        .is_some_and(is_this_call)
}

/// `this(…)`: a constructor that hands over to another one of its class.
pub fn is_this_call(statement: Node) -> bool {
    statement.kind() == "explicit_constructor_invocation"
        && statement
            .child_by_field_name("constructor")
            .is_some_and(|called| called.kind() == "this")
}

pub fn dimension_count(dimensions: Option<Node>) -> usize {
    dimensions.map_or(0, |written| {
        children(written).iter().filter(|part| part.kind() == "[").count()
    })
}

/// Whether the declaration has an annotation of one of the simple names.
pub fn annotated(file: &SourceFile, declaration: Node, wanted: &[&str]) -> bool {
    annotation_names(file, declaration)
        .iter()
        .any(|name| wanted.contains(&name.rsplit('.').next().unwrap_or(name)))
}

/// Whether the node is inside `outer`, with nothing between them that ends the search.
pub fn is_within(node: Node, outer: Node, ends: impl Fn(Node) -> bool) -> bool {
    let mut above = parent(node);
    while let Some(at) = above {
        if at.id() == outer.id() {
            return true;
        }
        if ends(at) {
            return false;
        }
        above = parent(at);
    }
    false
}
