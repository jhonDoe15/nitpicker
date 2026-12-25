//! `arrays/function-lists.mts`: where the list that a function returns comes from.
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::declared::members::{Step, key_of, member_step};
use crate::typescript::rules::support::view::Node;

fn splits_text(node: Node) -> bool {
    node.is("MemberExpression")
        && node
            .node("property")
            .is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some("split"))
}

/// What the node sets for a member or a variable with the name.
fn value_named<'s>(node: Node<'s>, name: &str) -> Option<Node<'s>> {
    let (named, value) = match node.kind() {
        "Property" => (key_of(node), "value"),
        "VariableDeclarator" => (name_of(node.node("id")), "init"),
        "AssignmentExpression" => {
            let target = node.node("left")?;
            let member = if target.is("MemberExpression") {
                member_step(target)
            } else {
                name_of(Some(target)).map(Step::Member)
            };
            let Some(Step::Member(set)) = member else { return None };
            (Some(set), "right")
        }
        _ => return None,
    };
    node.node(value).filter(|_| named.as_deref() == Some(name))
}

/// The name a chain of calls and members starts from.
fn root_name(value: Node) -> Option<String> {
    let mut root = value;
    loop {
        root = match root.kind() {
            "CallExpression" => root.node("callee")?,
            "MemberExpression" => root.node("object")?,
            _ => return name_of(Some(root)),
        };
    }
}

/// Whether the body splits a text for the list: for a member, where the member is set or a name it is made from.
pub fn makes_lines(body: Node, step: Option<&Step>) -> bool {
    let within = |node: Node| std::iter::once(node).chain(node.subtree()).any(splits_text);
    let Some(Step::Member(name)) = step else {
        return within(body);
    };
    let mut names = vec![name.clone()];
    let mut next = 0;
    while let Some(name) = names.get(next).cloned() {
        next += 1;
        for value in std::iter::once(body)
            .chain(body.subtree())
            .filter_map(|node| value_named(node, &name))
        {
            if within(value) {
                return true;
            }
            names.extend(root_name(value).filter(|root| !names.contains(root)));
        }
    }
    false
}

/// The nodes of a function's body that are in no function nested in it.
pub fn own_nodes(body: Node) -> Vec<Node> {
    let mut nodes = vec![body];
    let mut index = 0;
    while index < nodes.len() {
        if index == 0 || !is_function_node(nodes[index]) {
            nodes.extend(nodes[index].children());
        }
        index += 1;
    }
    nodes
}
