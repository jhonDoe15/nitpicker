//! Which variables of a function carry a value: the typed text, or the answer to it.
use crate::typescript::rules::react::effects::declared_variables;
use crate::typescript::rules::react::{is_function, is_property_name, own_nodes};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::HashSet;

pub type Values = HashSet<SymbolId>;

/// A function, the variables in it that hold the text, and the call that reached it.
#[derive(Clone)]
pub struct Run<'s> {
    pub function: Node<'s>,
    pub text: Values,
    pub call: Option<Node<'s>>,
}

pub struct Binding<'s> {
    names: Vec<SymbolId>,
    value: Node<'s>,
}

pub fn variables_in(scopes: &Scopes, root: Node) -> Vec<SymbolId> {
    let names = root
        .descendants()
        .into_iter()
        .filter(|node| node.is("Identifier") && !is_property_name(*node));
    names.filter_map(|name| variable_of(scopes, name)).collect()
}

pub fn mentions(scopes: &Scopes, root: Node, values: &Values) -> bool {
    !values.is_empty()
        && variables_in(scopes, root)
            .iter()
            .any(|variable| values.contains(variable))
}

/// The value names one of the variables somewhere else than in what an `await` in it waits for.
pub fn mentions_outside_awaits(scopes: &Scopes, root: Node, values: &Values) -> bool {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let named = node.is("Identifier") && !is_property_name(node);
        if named && variable_of(scopes, node).is_some_and(|variable| values.contains(&variable)) {
            return true;
        }
        if !node.is("AwaitExpression") {
            pending.extend(node.children());
        }
    }
    false
}

fn binding_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Binding<'s>> {
    if node.is("VariableDeclarator") {
        return Some(Binding {
            value: node.node("init")?,
            names: declared_variables(scopes, node),
        });
    }
    let left = node.node("left").filter(|_| node.is("AssignmentExpression"))?;
    let names = if left.is("MemberExpression") {
        Vec::new()
    } else {
        variables_in(scopes, left)
    };
    Some(Binding {
        names,
        value: node.node("right")?,
    })
}

/// The declarations and assignments of a function, as written.
pub fn bindings_in<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> Vec<Binding<'s>> {
    let mut found: Vec<Binding> = own_nodes(function)
        .into_iter()
        .filter_map(|node| binding_of(scopes, node))
        .collect();
    found.sort_by_key(|binding| binding.value.start());
    found
}

pub fn grown(start: Values, bindings: &[Binding], carries: impl Fn(Node, &Values) -> bool) -> Values {
    let mut values = start;
    for binding in bindings {
        if !is_function(binding.value) && carries(binding.value, &values) {
            values.extend(&binding.names);
        }
    }
    values
}

/// Whether the variable is declared inside a function.
pub fn is_inside(scopes: &Scopes, variable: SymbolId) -> bool {
    !scopes.is_top_level(variable) && !scopes.defs(variable).is_empty()
}

/// Whether the variable gets another value after the one it is declared with.
pub fn is_reassigned(scopes: &Scopes, variable: SymbolId) -> bool {
    let definitions = scopes.defs(variable);
    scopes
        .references(variable)
        .iter()
        .any(|reference| reference.write && definitions.iter().all(|each| each.name != reference.identifier))
}
