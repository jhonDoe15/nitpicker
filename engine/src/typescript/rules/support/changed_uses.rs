//! `changed-uses.mts`: whether a variable is handed to a call or changed through one of its members.
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MUTATORS: &str = "add clear copyWithin delete fill pop push reverse set shift sort splice unshift";
const COPYING: [&str; 5] = ["entries", "freeze", "fromEntries", "keys", "values"];

fn is_passed_on(node: Node) -> bool {
    let Some(call) = node
        .parent()
        .filter(|call| call.is("CallExpression") && call.nodes("arguments").contains(&node))
    else {
        return false;
    };
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return true;
    };
    let named = |part: &str| {
        callee
            .node(part)
            .and_then(|found| found.name().map(|name| name.into_owned()))
    };
    !(named("object").as_deref() == Some("Object")
        && named("property").is_some_and(|name| COPYING.contains(&name.as_str())))
}

fn is_written(member: Node) -> bool {
    member.parent().is_some_and(|user| {
        let assigned = user.is("AssignmentExpression") && user.node("left") == Some(member);
        assigned
            || user.is("UpdateExpression")
            || user.is("UnaryExpression") && user.text("operator").as_deref() == Some("delete")
    })
}

fn is_mutator_call(member: Node) -> bool {
    let called = member
        .parent()
        .is_some_and(|user| user.is("CallExpression") && user.node("callee") == Some(member));
    called
        && member
            .node("property")
            .and_then(|property| property.name().map(|name| name.into_owned()))
            .is_some_and(|name| MUTATORS.split(' ').any(|known| known == name))
}

fn is_mutated_through(identifier: Node) -> bool {
    let mut node = identifier;
    while let Some(parent) = node
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(node))
    {
        if is_written(parent) || is_mutator_call(parent) {
            return true;
        }
        node = parent;
    }
    false
}

fn references_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Vec<Node<'v>> {
    let symbol = if node.is("Identifier") {
        variable_of(scopes, node)
    } else {
        None
    };
    symbol
        .into_iter()
        .flat_map(|symbol| scopes.references(symbol))
        .map(|reference| reference.identifier)
        .collect()
}

pub fn is_handed_on<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    references_of(scopes, node).into_iter().any(is_passed_on)
}

pub fn is_changed<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    references_of(scopes, node)
        .into_iter()
        .any(|identifier| is_passed_on(identifier) || is_mutated_through(identifier))
}
