//! Whether somebody waits for a call.
use crate::typescript::failures::calls::view::{View, method, view};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

/// Methods of a promise.
const SETTLES: &[&str] = &["then", "catch", "finally"];
const EACH: &[&str] = &["map", "flatMap"];

fn is_combined(call: &CallExpression) -> bool {
    method(call).is_some_and(|(object, _)| matches!(view(object), View::Name(name) if name.name == "Promise"))
}

fn kept(nodes: &Nodes, pattern: &BindingPattern, depth: usize) -> bool {
    let symbols = pattern.get_symbol_ids();
    symbols.into_iter().any(|symbol| {
        nodes
            .uses(symbol)
            .any(|used| depth < 4 && climb(nodes, used, depth + 1))
    })
}

/// The call that takes the value: as what it is called on, or as an argument.
fn taken(nodes: &Nodes, id: NodeId, call: &CallExpression, from: Span, depth: usize) -> bool {
    if call.callee.span().contains_inclusive(from) {
        return climb(nodes, id, depth);
    }
    if let Some((object, "push")) = method(call)
        && let View::Name(list) = view(object)
        && let Some(symbol) = nodes.symbol(list)
    {
        return nodes.uses(symbol).any(|used| {
            let (above, kind) = nodes.above(used);
            let is_all = matches!(kind, AstKind::CallExpression(all) if is_combined(all));
            is_all && depth < 4 && climb(nodes, above, depth + 1)
        });
    }
    let is_function = call.arguments.iter().any(|argument| {
        argument.span() == from
            && argument
                .as_expression()
                .is_some_and(|value| value.get_inner_expression().is_function())
    });
    let is_each = method(call).is_some_and(|(_, name)| EACH.contains(&name));
    let runs_it = is_function && !method(call).is_some_and(|(_, name)| name == "forEach");
    (is_each || runs_it || is_combined(call)) && climb(nodes, id, depth)
}

fn climb(nodes: &Nodes, id: NodeId, depth: usize) -> bool {
    let mut from = (id, nodes.semantic.nodes().kind(id).span());
    loop {
        let (above, kind) = nodes.above(from.0);
        match kind {
            AstKind::AwaitExpression(_) => return true,
            AstKind::ForOfStatement(each) => return each.r#await,
            AstKind::ReturnStatement(_) => match nodes.function(above) {
                Some(function) if returns_to_caller(nodes, function) => return true,
                Some(function) => from = (function, nodes.semantic.nodes().kind(function).span()),
                None => return false,
            },
            AstKind::ArrowFunctionExpression(arrow) => {
                if arrow.body.as_expression().is_none() {
                    return false;
                }
                if returns_to_caller(nodes, above) {
                    return true;
                }
                from = (above, arrow.span);
            }
            AstKind::CallExpression(call) => return taken(nodes, above, call, from.1, depth),
            AstKind::VariableDeclarator(variable) => return kept(nodes, &variable.id, depth),
            // `await git.version()` waits for something else than `git`, which was kept before.
            AstKind::StaticMemberExpression(member)
                if depth > 0 && !SETTLES.contains(&member.property.name.as_str()) =>
            {
                return false;
            }
            AstKind::StaticMemberExpression(_)
            | AstKind::ArrayExpression(_)
            | AstKind::ConditionalExpression(_)
            | AstKind::LogicalExpression(_)
            | AstKind::SpreadElement(_) => from = (above, kind.span()),
            _ => return false,
        }
    }
}

/// The function is no callback, so what it returns goes to whoever calls it.
fn returns_to_caller(nodes: &Nodes, function: NodeId) -> bool {
    !matches!(nodes.above(function).1, AstKind::CallExpression(_))
}

/// The call is awaited, returned, or one of the promises that are awaited together.
pub fn is_awaited(nodes: &Nodes, call: &CallExpression) -> bool {
    climb(nodes, call.node_id.get(), 0)
}

pub fn function_body<'b>(value: &'b Expression<'b>) -> Option<Span> {
    match value.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => Some(arrow.span),
        Expression::FunctionExpression(function) => Some(function.span),
        _ => None,
    }
}
