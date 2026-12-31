//! `a.equals(b)` read as `a == b` where the values decide it, and constants of an enum as values.
use crate::conditions::flow::Scope;
use crate::conditions::node::{Node, Tree, any, literal, rebuilt, written};
use crate::conditions::widths::Label;

fn is_value_literal(node: &Node) -> bool {
    node.is("literal") && matches!(node.literal, Some("string" | "boolean" | "enum"))
}

/// Whether the literal has exactly the type that the other side boxes, so that `equals` compares their values.
fn is_boxed(literal: &Node, other: &Node, scope: &Scope) -> bool {
    let name = other.value.as_ref().filter(|_| other.is("name"));
    let boxed = match name.and_then(|name| scope.types.get(name)).map(|of| &**of) {
        Some("Integer") => Label::Int,
        Some("Long") => Label::Long,
        Some("Character") => Label::Char,
        _ => return false,
    };
    let label = match literal.width.and_then(Label::of) {
        Some(label) => Some(label),
        None => literal.literal.filter(|of| *of == "char").map(|_| Label::Char),
    };
    literal.is("literal") && label == Some(boxed)
}

fn sides_of(call: &Node) -> Option<(&Tree, &Tree)> {
    let callee = call.children.first().filter(|_| call.is("call"))?;
    let owner = callee
        .children
        .first()
        .filter(|_| callee.is("member") && callee.value_is("equals"))?;
    let is_objects = owner.is_name("free") && owner.value_is("java.util.Objects");
    match (is_objects, &call.children[1..]) {
        (true, [left, right]) => Some((left, right)),
        (false, [other]) => Some((owner, other)),
        _ => None,
    }
}

fn equality(call: &Node, scope: &Scope) -> Option<Node> {
    let (left, right) = sides_of(call)?;
    let compares_values = is_value_literal(left)
        || is_value_literal(right)
        || is_boxed(left, right, scope)
        || is_boxed(right, left, scope);
    compares_values.then(|| Node {
        kind: "binary",
        value: Some("==".into()),
        equal: true,
        ..call.with(vec![left.clone(), right.clone()])
    })
}

fn constant(node: &Node, scope: &Scope) -> Option<Node> {
    let owner = node
        .children
        .first()
        .filter(|owner| node.is("member") && owner.is("name"))?;
    let constant = format!("{}.{}", written(owner.text.as_ref()), written(node.value.as_ref()));
    scope.enums.contains(&constant).then(|| Node {
        text: Some(constant.as_str().into()),
        ..literal("enum", &constant)
    })
}

pub fn with_value_equality(tree: &Tree, scope: &Scope) -> Tree {
    if !any(tree, &|node| node.is("member")) {
        return tree.clone();
    }
    rebuilt(tree, &mut |node, children| {
        let built = node.with(children);
        let read = constant(&built, scope).or_else(|| equality(&built, scope));
        Tree::new(read.unwrap_or(built))
    })
}
