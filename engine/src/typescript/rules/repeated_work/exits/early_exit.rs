//! `no-work-before-early-exit`: a value worked out right before an early exit that leaves without reading it.
//! Ported from `no-work-before-early-exit.mts`.
use super::guards::{is_early_exit, is_guard_test, is_settled_across_await, is_type_query};
use super::pure_work::{is_costly, is_pure_work};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::innermost_repeat;
use crate::typescript::rules::repeated_runs::some_node;
use crate::typescript::rules::repeated_work::calls::is_settled;
use crate::typescript::rules::repeated_work::plain;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const RULE: &str = "no-work-before-early-exit";
const BRANCHING: &[&str] = &["ConditionalExpression", "LogicalExpression"];

/// A part of the namespaced name of a JSX element (`<name:part />`): the ESLint scope manager reads the name there, oxc does not.
fn read_in_namespaced_name(scopes: &Scopes, node: Node, name: &str, symbol: SymbolId) -> bool {
    node.is("JSXIdentifier")
        && node.name().as_deref() == Some(name)
        && node
            .parent()
            .filter(|parent| parent.is("JSXNamespacedName"))
            .and_then(|parent| parent.parent())
            .is_some_and(|element| element.is("JSXOpeningElement") || element.is("JSXClosingElement"))
        && scopes.variable_by_name(name, node.start()) == Some(symbol)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let namespaced: Vec<Node> = view
        .nodes()
        .filter(|node| node.is("JSXIdentifier") && node.parent().is_some_and(|parent| parent.is("JSXNamespacedName")))
        .collect();
    let mut found = Vec::new();
    for declaration in view.nodes().filter(|node| node.is("VariableDeclaration")) {
        let declarators = declaration.nodes("declarations");
        let [declarator] = declarators.as_slice() else { continue };
        let Some(parent) = declaration
            .parent()
            .filter(|parent| parent.is("BlockStatement") || parent.is("Program"))
        else {
            continue;
        };
        let (Some(id), Some(init)) = (
            declarator.node("id").filter(|id| id.is("Identifier")),
            declarator.node("init"),
        ) else {
            continue;
        };
        if declaration.text("kind").as_deref() != Some("const") || BRANCHING.contains(&plain(init).kind()) {
            continue;
        }
        let statements = parent.list("body");
        let next = statements
            .iter()
            .position(|statement| *statement == Some(declaration))
            .and_then(|index| statements.get(index + 1).copied().flatten());
        let Some(name) = id.name() else { continue };
        let Some(symbol) = variable_of(scopes, id) else {
            continue;
        };
        let names: Vec<_> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
        let read_later = scopes
            .references_with_types(symbol)
            .iter()
            .any(|reference| !names.contains(&reference.identifier) && (reference.read || reference.as_type))
            || namespaced
                .iter()
                .any(|node| read_in_namespaced_name(scopes, *node, &name, symbol));
        if !read_later || !is_early_exit(scopes, next, &name) {
            continue;
        }
        let Some(test) = next.and_then(|next| next.node("test")) else {
            continue;
        };
        let type_query = is_type_query(init) && innermost_repeat(declaration).is_some();
        let flagged = if type_query {
            is_guard_test(test)
        } else {
            is_settled(test)
                && is_costly(scopes, init)
                && is_pure_work(scopes, init)
                && (!some_node(init, &mut |child| child.is("AwaitExpression")) || is_settled_across_await(scopes, test))
        };
        if flagged {
            found.push((*declarator, format!(
                "`{name}` is worked out before the early exit on the next line, which leaves without reading it, so \
                 every call that \
                 takes the exit pays for it and throws it away. Move the declaration below the exit; keep it here only \
                 if its error must be raised on that path too."
            )));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
