//! Controls that are drawn elsewhere: callbacks that a hook or helper of the project runs with a row, and tables of
//! columns held in a variable.
use super::states::States;
use crate::typescript::row_fetches::find::{Body, Module, function_named};
use crate::typescript::stale_copy::child::callee_name;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const MAPS: [&str; 3] = ["map", "flatMap", "forEach"];

/// The call that gets the function as a property of an object, and the property.
pub fn handed_to<'b>(nodes: &Nodes<'b>, function: NodeId) -> Option<(NodeId, &'b str)> {
    let (above, kind) = nodes.above(function);
    let AstKind::ObjectProperty(property) = kind else {
        return None;
    };
    let name = nodes.text(property.key.span());
    let (object, _) = nodes.above(above);
    let (call, kind) = nodes.above(object);
    matches!(kind, AstKind::CallExpression(_)).then_some((call, name))
}

fn is_row(nodes: &Nodes, value: &Expression) -> bool {
    match value.get_inner_expression() {
        Expression::StaticMemberExpression(member) => member.property.name == "original",
        Expression::Identifier(name) => {
            let Some(symbol) = nodes.symbol(name) else {
                return false;
            };
            let declared = nodes.semantic.scoping().symbol_declaration(symbol);
            let Some(function) = nodes.function(declared) else {
                return false;
            };
            matches!(nodes.above(function).1, AstKind::CallExpression(call)
                if callee_name(call).is_some_and(|name| MAPS.contains(&name)))
                || matches!(nodes.above(function).1, AstKind::ObjectProperty(property)
                    if matches!(nodes.text(property.key.span()), "cell" | "render"))
        }
        _ => false,
    }
}

/// A function of the project that gets the call runs its `property` with a row at `place`.
pub fn runs_with_row(states: &States, module: Module, call: NodeId, property: &str, place: usize) -> bool {
    let AstKind::CallExpression(call) = states.nodes.semantic.nodes().kind(call) else {
        return false;
    };
    let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
        return false;
    };
    let mut found = false;
    function_named(module, &callee.name, &mut |module, callable| {
        let span = match callable.body {
            Body::Block(body) => body.span,
            Body::Expression(expression) => expression.span(),
        };
        let nodes = Nodes::of(module.program);
        found |= nodes.within(span).any(|(_, kind)| {
            matches!(kind, AstKind::CallExpression(inner)
                if callee_name(inner) == Some(property)
                    && inner.arguments.get(place).and_then(Argument::as_expression)
                        .is_some_and(|value| is_row(&nodes, value)))
        });
    });
    found
}

/// Where a node of a table or a list that a variable holds is drawn: the uses of the variable inside JSX.
pub fn drawn_at(nodes: &Nodes, id: NodeId, body: Span) -> Vec<NodeId> {
    let all = nodes.semantic.nodes();
    let held = all.ancestor_ids(id).find_map(|above| match all.kind(above) {
        AstKind::VariableDeclarator(declarator)
            if matches!(all.parent_kind(all.parent_id(above)), AstKind::FunctionBody(found) if found.span == body) =>
        {
            declarator.id.get_binding_identifier()?.symbol_id.get()
        }
        _ => None,
    });
    let Some(symbol) = held else {
        return vec![id];
    };
    nodes
        .uses(symbol)
        .filter(|used| {
            all.ancestor_kinds(*used)
                .any(|above| matches!(above, AstKind::JSXExpressionContainer(_)))
        })
        .collect()
}
