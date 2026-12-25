use super::Rows;
use crate::typescript::ignored_falsy::destination;
use crate::typescript::ignored_falsy::field::{Empty, Use, empty};
use crate::typescript::ignored_falsy::origin::path;
use crate::typescript::ignored_falsy::{Context, message};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression};
use oxc_semantic::NodeId;

fn picked<'b>(context: &Context<'_, 'b>, call: &'b CallExpression<'b>) -> Option<&'b Expression<'b>> {
    let name = match &call.callee {
        Expression::Identifier(name) => name.name.as_str(),
        Expression::StaticMemberExpression(member) => member.property.name.as_str(),
        _ => return None,
    };
    let first = call.arguments.first().and_then(Argument::as_expression);
    let second = call.arguments.get(1).and_then(Argument::as_expression);
    match name {
        "pickBy" => {
            let truthy = second.is_none_or(|test| {
                let text = context.text(test);
                text == "Boolean" || text.ends_with("identity")
            });
            first.filter(|_| truthy)
        }
        "filter" => {
            let Expression::StaticMemberExpression(member) = &call.callee else {
                return None;
            };
            let Expression::CallExpression(entries) = &member.object else {
                return None;
            };
            let value = keeps_value(first?)?;
            (context.text(&entries.callee) == "Object.entries" && value)
                .then(|| entries.arguments.first().and_then(Argument::as_expression))?
        }
        _ => None,
    }
}

fn keeps_value(test: &Expression) -> Option<bool> {
    let Expression::ArrowFunctionExpression(arrow) = test else {
        return None;
    };
    let BindingPattern::ArrayPattern(pattern) = &arrow.params.items.first()?.pattern else {
        return None;
    };
    let value = pattern.elements.get(1)?.as_ref()?.get_binding_identifier()?;
    let body = arrow.get_expression()?;
    Some(matches!(body, Expression::Identifier(name) if name.name == value.name))
}

pub fn call<'b>(context: &Context<'_, 'b>, rows: &mut Rows, id: NodeId, call: &'b CallExpression<'b>) {
    let Some(object) = picked(context, call) else { return };
    if path(object).is_none() || !context.is_stored_from(call.span.start) {
        return;
    }
    let Some(origin) = context.origins.of_value(&context.fields, object) else {
        return;
    };
    let Some(shape) = &origin.shape else { return };
    let Some(target) = destination::of_object(context.nodes, &context.fields, id, 0) else {
        return;
    };
    if target.new || target.usage != Use::Change {
        return;
    }
    let mut names: Vec<&String> = shape.keys().collect();
    names.sort();
    let lost = names.into_iter().find_map(|name| {
        let found = empty(name, std::slice::from_ref(&shape[name]), Use::Change, || {
            context.is_shown_as_zero(&[name])
        })?;
        (found != Empty::Text).then_some((name, found))
    });
    if let Some((name, found)) = lost {
        rows.entry(call.span.start)
            .or_insert(message::dropped(context.nodes.text(call.span), found, name));
    }
}
