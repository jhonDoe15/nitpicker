//! What the components that a component hands its props to, and the hooks it gives them to, keep of them.
use super::derive::Sources;
use super::forms::{Forms, attribute, value_of};
use super::uses::Uses;
use super::{Child, Copy, MAX_DEPTH, Reading, declarators, states};
use crate::typescript::row_fetches::find::{Body, function_named};
use crate::typescript::stale_copy::mount::{self, Keys};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression, JSXAttributeItem, JSXElementName, Statement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

/// An early `return` that depends on what a hook answers takes the rest of the component away while it loads.
fn waits(nodes: &Nodes, statements: &[Statement], before: u32) -> bool {
    let hooked = |test: &Expression| {
        nodes.names(test.span()).any(|symbol| {
            let init = nodes.declarator(symbol).and_then(|declarator| declarator.init.as_ref());
            matches!(init.map(Expression::get_inner_expression), Some(Expression::CallExpression(call))
                if super::callee_name(call).is_some_and(|name| name.starts_with("use") && name != "useState"))
        })
    };
    statements
        .iter()
        .take_while(|statement| statement.span().end <= before)
        .any(|statement| matches!(statement, Statement::IfStatement(branch) if hooked(&branch.test)))
}

pub fn copies<'b>(
    reading: &mut Reading<'_>,
    nodes: &Nodes<'b>,
    sources: &Sources<'_, 'b>,
    component: NodeId,
    body: Span,
    statements: &'b [Statement<'b>],
) -> Vec<Copy> {
    let mut copies = Vec::new();
    for (id, kind) in nodes.within(body) {
        let AstKind::JSXOpeningElement(element) = kind else {
            continue;
        };
        let JSXElementName::IdentifierReference(name) = &element.name else {
            continue;
        };
        if waits(nodes, statements, element.span.start) {
            continue;
        }
        let renewed = element.attributes.iter().any(|attribute| match attribute {
            JSXAttributeItem::Attribute(found) => matches!(found.name.get_identifier().name.as_str(), "key" | "ref"),
            JSXAttributeItem::SpreadAttribute(_) => false,
        });
        if renewed || mount::survives(reading.module, nodes, id, component, &Keys::default()).is_none() {
            continue;
        }
        let child: std::rc::Rc<Child> = reading.child(&name.name);
        for copy in &child.copies {
            let passed = attribute(element, &copy.prop)
                .and_then(value_of)
                .and_then(|value| sources.of_expression(value));
            if let Some(found) = passed {
                copies.push(Copy {
                    prop: found.prop,
                    through: Some(copy.through.clone().unwrap_or_else(|| name.name.to_string())),
                    at: element.span,
                    label: copy.label.clone(),
                    kind: copy.kind,
                    state: None,
                });
            }
        }
    }
    copies
}

/// The copies that a hook of the project makes of what it is given.
pub fn hooks<'b>(reading: &mut Reading, sources: &Sources<'_, 'b>, statements: &'b [Statement<'b>]) -> Vec<Copy> {
    let mut copies = Vec::new();
    for declarator in declarators(statements) {
        let Some(Expression::CallExpression(call)) = declarator.init.as_ref().map(Expression::get_inner_expression)
        else {
            continue;
        };
        let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            continue;
        };
        if !callee.name.starts_with("use") || call.arguments.is_empty() || reading.depth >= MAX_DEPTH {
            continue;
        }
        function_named(reading.module, &callee.name, &mut |found, callable| {
            let Body::Block(body) = callable.body else {
                return;
            };
            let nodes = Nodes::of(found.program);
            let Some(component) = nodes.owner(body.span) else {
                return;
            };
            let parameters = Sources::parameters(&nodes, callable);
            let uses = Uses {
                nodes: &nodes,
                props: parameters,
                body: body.span,
                component,
            };
            let mut kept = states(&uses, &body.statements);
            let forms = Forms {
                module: found,
                nodes: &nodes,
                sources: &uses.props,
                body: body.span,
            };
            kept.extend(forms.copies(&body.statements));
            for copy in kept {
                let place = callable.params.items.iter().position(|item| {
                    item.pattern
                        .get_binding_identifier()
                        .is_some_and(|id| id.name == copy.prop.as_str())
                });
                let given = place
                    .and_then(|place| call.arguments.get(place))
                    .and_then(Argument::as_expression)
                    .and_then(|argument| sources.of_expression(argument));
                if let Some(given) = given {
                    copies.push(Copy {
                        prop: given.prop,
                        at: call.span,
                        state: None,
                        ..copy.clone()
                    });
                }
            }
        });
    }
    copies
}
