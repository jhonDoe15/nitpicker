//! Ported from `closeScope` of `scope/close-owners.mts`: the long-lived scope a field or a variable belongs to, when
//! it has a close function.
use super::close::closers_of;
use crate::typescript::rules::runtime::catch_names::defs_of;
use crate::typescript::rules::runtime::globals::{arguments_owner, is_built_in};
use crate::typescript::rules::support::nodes::unwrap_expression;
use crate::typescript::rules::support::scope::{DefKind, ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;

pub struct CloseScope<'v> {
    pub container: Node<'v>,
    pub closers: Vec<Node<'v>>,
}

/// Follows member objects from `expression` to the member whose object is `this`, or to the last expression that
/// is not a member of something else.
fn chain_end<'v>(start: Node<'v>) -> Node<'v> {
    let mut current = start;
    loop {
        let inner = unwrap_expression(current);
        match inner
            .node("object")
            .filter(|object| inner.is("MemberExpression") && !object.is("ThisExpression"))
        {
            Some(object) => current = object,
            None => return current,
        }
    }
}

fn this_field(expression: Node) -> Option<Node> {
    let field = unwrap_expression(chain_end(unwrap_expression(expression)));
    field
        .node("object")
        .filter(|object| field.is("MemberExpression") && object.is("ThisExpression"))
        .map(|_| field)
}

pub fn root_identifier(expression: Node) -> Option<Node> {
    let mut current = unwrap_expression(expression);
    loop {
        let inner = unwrap_expression(current);
        match inner.node("object").filter(|_| inner.is("MemberExpression")) {
            Some(object) => current = object,
            None => break,
        }
    }
    Some(unwrap_expression(current)).filter(|node| node.is("Identifier"))
}

/// The block of a variable no declaration in the file makes: `arguments` of the nearest function, or a built-in
/// global of the program.
fn implicit_container<'v>(identifier: Node<'v>, name: &str) -> Option<Node<'v>> {
    if name == "arguments" {
        return arguments_owner(identifier);
    }
    if is_built_in(name) {
        identifier.ancestors().find(|ancestor| ancestor.is("Program"))
    } else {
        None
    }
}

fn container_of<'v>(scopes: &Scopes<'_, 'v>, expression: Node<'v>) -> Option<Node<'v>> {
    if let Some(field) = this_field(expression) {
        return field.ancestors().find(|ancestor| ancestor.is("ClassBody"));
    }
    let identifier = root_identifier(expression)?;
    let name = identifier.name()?;
    let Some(variable) = scopes.variable_by_name(&name, identifier.start()) else {
        return implicit_container(identifier, &name);
    };
    let (kind, block) = scopes.scope_of(variable)?;
    let declared = defs_of(scopes, variable)
        .iter()
        .all(|definition| definition.kind == DefKind::Variable);
    (declared && matches!(kind, ScopeKind::Function | ScopeKind::Module | ScopeKind::Global)).then_some(block)
}

pub fn close_scope<'v>(scopes: &Scopes<'_, 'v>, expression: Node<'v>) -> Option<CloseScope<'v>> {
    let container = container_of(scopes, expression)?;
    let closers = closers_of(container);
    (!closers.is_empty()).then_some(CloseScope { container, closers })
}
