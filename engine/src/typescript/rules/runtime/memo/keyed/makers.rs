//! Ported from `keyed/makers.mts`: whether what holds a map lives longer than one call.
use super::owners::creations::{function_binding, is_made_in_calls};
use super::owners::one_operation::{is_class_for_one_operation, is_given_one_operation};
use crate::typescript::rules::lifecycles::close_scopes::function_name;
use crate::typescript::rules::runtime::lifecycles::scopes::is_hook_name;
use crate::typescript::rules::runtime::walk::without_nested;
use crate::typescript::rules::support::nodes::{is_function, name_of, unwrap_expression};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

pub const NESTED: &[&str] = &[
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "ClassBody",
];

pub fn own_nodes(root: Node) -> Vec<Node> {
    without_nested(root, NESTED)
}

/// `staticMethod`: the name and the receiver of a method call.
pub fn static_method(call: Node) -> Option<(String, Node)> {
    let callee = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    Some((name_of(Some(property))?, callee.node("object")?))
}

pub fn returned_from(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![unwrap_expression(body)];
    }
    let returns = own_nodes(body).into_iter().filter(|node| node.is("ReturnStatement"));
    returns
        .filter_map(|node| node.node("argument"))
        .map(unwrap_expression)
        .collect()
}

/// What a call of a function hands out: the nodes it returns, and the names among them.
#[derive(Default)]
pub struct HandedOut {
    nodes: HashSet<u32>,
    names: HashSet<String>,
}

impl HandedOut {
    fn add(&mut self, value: Node) {
        match value.kind() {
            "Identifier" => self.names.extend(name_of(Some(value))),
            "ObjectExpression" => {
                let properties = value
                    .nodes("properties")
                    .into_iter()
                    .filter(|property| property.is("Property"));
                properties
                    .filter_map(|property| property.node("value"))
                    .for_each(|value| self.add(value));
            }
            _ => {
                self.nodes.insert(value.index);
            }
        }
    }

    pub fn by(container: Node) -> Self {
        let mut handed = HandedOut::default();
        let values = if is_function(container) {
            returned_from(container)
        } else {
            Vec::new()
        };
        for value in values {
            handed.add(value);
        }
        handed
    }

    fn holds(&self, function: Node) -> bool {
        self.nodes.contains(&function.index) || function_name(function).is_some_and(|name| self.names.contains(&name))
    }
}

fn is_lasting_function<'v>(scopes: &Scopes<'_, 'v>, maker: Node<'v>) -> bool {
    !is_hook_name(name_of(function_binding(maker)).as_deref())
        && !is_given_one_operation(maker)
        && !is_made_in_calls(scopes, maker)
}

pub fn is_lasting_owner<'v>(source: &str, scopes: &Scopes<'_, 'v>, container: Node<'v>) -> bool {
    if container.is("ClassBody") {
        let made_in_calls = container.parent().is_some_and(|class| is_made_in_calls(scopes, class));
        return !made_in_calls && !is_class_for_one_operation(source, container);
    }
    if is_function(container) {
        is_lasting_function(scopes, container)
    } else {
        container.is("Program")
    }
}

pub fn is_stored_after_return(at: Node, container: Node, handed_out: &HandedOut) -> bool {
    if !is_function(container) {
        return true;
    }
    let around: Vec<Node> = at.ancestors().filter(|ancestor| is_function(*ancestor)).collect();
    let [.., handed, outermost] = around.as_slice() else {
        return false;
    };
    *outermost == container && handed_out.holds(*handed)
}
