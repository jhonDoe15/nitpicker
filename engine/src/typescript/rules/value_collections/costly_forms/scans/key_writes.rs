//! `key-writes.mts`: whether the repeats write the compared key of an item of the searched list.
use super::super::lookup::read_only::is_assignment_target;
use super::super::runs::eslint_references;
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, some_node, unwrapped};
use crate::typescript::rules::repeated_work::text_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

pub struct Walked<'v, 't> {
    pub text: &'t str,
    pub node: Node<'v>,
    pub list: Node<'v>,
}

impl<'v> Walked<'v, '_> {
    fn list_text(&self) -> &str {
        text_of(self.text, self.list)
    }

    fn mentions(&self, node: Node<'v>) -> bool {
        some_node(node, &mut |child| text_of(self.text, child) == self.list_text())
    }

    fn walks_list(&self, function: Node<'v>) -> bool {
        let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
            return false;
        };
        let receiver = called_member(call).and_then(|callee| callee.node("object"));
        let first = call
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .filter(|first| *first != function);
        receiver.into_iter().chain(first).any(|node| self.mentions(node))
    }
}

fn holds<'v>(identifier: Node<'v>, search: Node<'v>) -> bool {
    identifier.parent().is_some_and(|parent| {
        let value = if parent.is("VariableDeclarator") {
            parent.node("init")
        } else {
            parent.node("right").filter(|_| parent.is("AssignmentExpression"))
        };
        value.is_some_and(|value| value.contains(search))
    })
}

fn is_item_of_list<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>, walked: &Walked<'v, '_>) -> bool {
    let Some(symbol) = variable_of(scopes, identifier) else {
        return false;
    };
    let definitions = scopes.defs(symbol);
    if eslint_references(scopes, symbol)
        .iter()
        .any(|reference| reference.write && holds(reference.identifier, walked.node))
        || definitions.iter().any(|definition| holds(definition.name, walked.node))
    {
        return true;
    }
    definitions.iter().any(|definition| {
        if definition.kind == DefKind::Parameter {
            return is_function(definition.node) && walked.walks_list(definition.node);
        }
        let around = definition.node.parent().and_then(|declaration| declaration.parent());
        around
            .filter(|around| around.is("ForOfStatement"))
            .and_then(|around| around.node("right"))
            .is_some_and(|right| walked.mentions(right))
    })
}

fn reaches_item<'v>(scopes: &Scopes<'_, 'v>, written: Node<'v>, walked: &Walked<'v, '_>) -> bool {
    let mut link = unwrapped(written);
    loop {
        if link == walked.node {
            return true;
        }
        if !link.is("MemberExpression") {
            return link.is("Identifier") && is_item_of_list(scopes, link, walked);
        }
        let Some(object) = link.node("object") else {
            return false;
        };
        if link.flag("computed") && text_of(walked.text, object) == walked.list_text() {
            return true;
        }
        link = unwrapped(object);
    }
}

fn assigns_key(node: Node, names: &[&str]) -> bool {
    node.is("ObjectExpression")
        && node.nodes("properties").into_iter().any(|property| {
            property.is("Property")
                && property
                    .node("key")
                    .filter(|key| key.is("Identifier"))
                    .and_then(|key| key.name())
                    .is_some_and(|key| names.contains(&&*key))
        })
}

fn assigned_into<'v>(node: Node<'v>, names: &[&str]) -> Option<Node<'v>> {
    let callee = node.is("CallExpression").then(|| called_member(node)).flatten()?;
    let object = callee.node("object")?;
    if member_name(callee).as_deref() != Some("assign")
        || !object.is("Identifier")
        || object.name().as_deref() != Some("Object")
    {
        return None;
    }
    let arguments = node.list("arguments");
    let (target, sources) = arguments.split_first()?;
    target.filter(|_| sources.iter().flatten().any(|source| assigns_key(*source, names)))
}

/// `writesKey`.
pub fn writes_key<'v>(scopes: &Scopes<'_, 'v>, around: Node<'v>, walked: &Walked<'v, '_>, keys: &[String]) -> bool {
    let names: Vec<&str> = keys
        .iter()
        .filter_map(|key| key.rsplit('.').find(|part| !part.ends_with(')')))
        .collect();
    some_node(around, &mut |node| {
        if member_name(node).is_some_and(|name| names.contains(&name.as_str())) && is_assignment_target(node) {
            return node
                .node("object")
                .is_some_and(|object| reaches_item(scopes, object, walked));
        }
        assigned_into(node, &names).is_some_and(|target| reaches_item(scopes, target, walked))
    })
}
