use super::guard::moves_with;
use super::{Rows, Value};
use crate::typescript::ignored_falsy::destination::{self, Target};
use crate::typescript::ignored_falsy::field::shapes::{Type, key_name};
use crate::typescript::ignored_falsy::field::{Empty, Use, names};
use crate::typescript::ignored_falsy::origin::Sent;
use crate::typescript::ignored_falsy::{Context, message};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, AssignmentTarget, Expression};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;
use oxc_syntax::operator::LogicalOperator;

fn chain<'b>(expression: &'b Expression<'b>, into: &mut Vec<&'b Expression<'b>>) {
    match expression.without_parentheses() {
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::Or => {
            chain(&logical.left, into);
            chain(&logical.right, into);
        }
        _ => into.push(expression),
    }
}

fn converted<'b>(expression: &'b Expression<'b>) -> Option<&'b Expression<'b>> {
    let Expression::CallExpression(call) = expression.without_parentheses() else {
        return None;
    };
    match &call.callee {
        Expression::Identifier(name) if matches!(name.name.as_str(), "Number" | "parseInt" | "parseFloat") => {
            call.arguments.first().and_then(Argument::as_expression)
        }
        _ => None,
    }
}

fn parts<'b>(kind: AstKind<'b>, context: &Context<'_, 'b>) -> Option<Vec<&'b Expression<'b>>> {
    let mut all = Vec::new();
    match kind {
        AstKind::LogicalExpression(logical) if logical.operator == LogicalOperator::Or => {
            chain(&logical.left, &mut all);
            chain(&logical.right, &mut all);
        }
        AstKind::ConditionalExpression(conditional)
            if context.text(&conditional.test) == context.text(&conditional.consequent) =>
        {
            all.push(&conditional.test);
            all.push(&conditional.alternate);
        }
        _ => return None,
    }
    Some(all)
}

struct Place<'f> {
    field: Option<String>,
    target: Option<Target<'f>>,
}

fn place<'f>(context: &'f Context, id: NodeId) -> Place<'f> {
    let (above_id, above) = context.nodes.above(id);
    match above {
        AstKind::ObjectProperty(property) => {
            let target = destination::of_object(context.nodes, &context.fields, above_id, 0);
            Place {
                field: key_name(&property.key),
                target,
            }
        }
        AstKind::AssignmentExpression(assignment) => match &assignment.left {
            AssignmentTarget::StaticMemberExpression(member) => {
                let target = match member.object.without_parentheses() {
                    Expression::Identifier(record) => destination::of_record(context.nodes, &context.fields, record, 0),
                    _ => None,
                };
                Place {
                    field: Some(member.property.name.to_string()),
                    target,
                }
            }
            _ => Place {
                field: None,
                target: None,
            },
        },
        AstKind::VariableDeclarator(declarator) => {
            let name = declarator.id.get_binding_identifier();
            let symbol = name.and_then(|name| name.symbol_id.get());
            let target = symbol.and_then(|symbol| destination::of_symbol(context.nodes, &context.fields, symbol, 0));
            Place {
                field: name.map(|name| name.name.to_string()),
                target,
            }
        }
        _ => Place {
            field: None,
            target: None,
        },
    }
}

fn is_nothing(expression: &Expression, empty: Empty) -> bool {
    match expression.without_parentheses() {
        Expression::NumericLiteral(found) => empty == Empty::Zero && found.value == 0.0,
        Expression::BooleanLiteral(found) => empty == Empty::False && !found.value,
        Expression::StringLiteral(found) => empty == Empty::Text && found.value.as_str() == Some(""),
        Expression::NullLiteral(_) => true,
        _ => false,
    }
}

fn is_undefined(expression: &Expression) -> bool {
    matches!(expression.without_parentheses(), Expression::Identifier(name) if name.name == "undefined")
}

pub fn expression<'b>(context: &Context<'_, 'b>, rows: &mut Rows, id: NodeId, kind: AstKind<'b>) {
    let (_, above) = context.nodes.above(id);
    if matches!(above, AstKind::LogicalExpression(outer) if outer.operator == LogicalOperator::Or) {
        return;
    }
    let span = kind.span();
    let written = context.nodes.text(span);
    let Some(all) = parts(kind, context) else { return };
    let Some((first, rest)) = all.split_first() else { return };
    let is_converted = converted(first).is_some();
    let tested = converted(first).unwrap_or(first);
    let place = place(context, id);
    let Some(last) = rest.last() else { return };
    let value = context.value(tested);
    let name = value.as_ref().map(|value| value.name);
    let field = place
        .field
        .clone()
        .or_else(|| name.map(String::from))
        .unwrap_or_default();
    if matches!(last.without_parentheses(), Expression::BooleanLiteral(found) if found.value) {
        let name = name.unwrap_or_default();
        if rest.len() == 1 && (names::is_flag(name) || names::is_flag(&field)) {
            rows.entry(span.start)
                .or_insert(message::always(written, context.text(tested)));
        }
        return;
    }
    let Some(value) = value else { return };
    report(
        context,
        rows,
        &Found {
            id,
            span,
            written,
            value,
            field,
            rest,
            place,
            is_converted,
        },
    );
}

struct Found<'a, 'b, 'f> {
    id: NodeId,
    span: oxc_span::Span,
    written: &'b str,
    value: Value<'b>,
    field: String,
    rest: &'a [&'b Expression<'b>],
    place: Place<'f>,
    is_converted: bool,
}

fn old_value<'b>(context: &Context<'_, 'b>, expression: &'b Expression<'b>, field: &str) -> bool {
    let Expression::StaticMemberExpression(member) = expression.without_parentheses() else {
        return false;
    };
    let Expression::Identifier(record) = member.object.without_parentheses() else {
        return false;
    };
    member.property.name.as_str() == field
        && destination::of_record(context.nodes, &context.fields, record, 0).is_some_and(|target| !target.new)
}

fn report<'b>(context: &Context<'_, 'b>, rows: &mut Rows, found: &Found<'_, 'b, '_>) {
    let Some(target) = found.place.target.as_ref() else {
        return;
    };
    let (shape, usage) = (target.shape, target.usage);
    let value = &found.value;
    let Some(last) = found.rest.last() else { return };
    let converted = found.is_converted;
    let empty = if converted {
        let mut read = Value {
            origin: value.origin.clone(),
            ..*value
        };
        read.origin.sent = Sent::Body;
        context.empty(&read, &found.field, shape, usage)
    } else {
        context.empty(value, &found.field, shape, usage)
    };
    let Some(empty) = empty else { return };
    if empty == Empty::Text && (target.new || usage != Use::Change) {
        return;
    }
    let other_type = match last.without_parentheses() {
        Expression::StringLiteral(_) => empty != Empty::Text,
        Expression::NumericLiteral(_) => empty != Empty::Zero,
        Expression::BooleanLiteral(_) => empty != Empty::False,
        _ => false,
    };
    if other_type {
        return;
    }
    let always = matches!(last.without_parentheses(), Expression::BooleanLiteral(found) if found.value);
    let declared = value
        .origin
        .shape
        .as_ref()
        .and_then(|shape| shape.get(value.name)?.kind);
    if always && !(declared == Some(Type::Flag) || declared.is_none() && names::is_flag(value.name)) {
        return;
    }
    let tested = context.text(value.expression);
    if is_undefined(last) && found.rest.len() == 1 {
        if !target.new {
            rows.entry(found.span.start)
                .or_insert(message::left_out(found.written, tested, empty));
        }
        return;
    }
    let one = matches!(last.without_parentheses(), Expression::NumericLiteral(found) if found.value == 1.0);
    if one && names::is_quantity(&found.field) {
        return;
    }
    let old = found.rest.iter().any(|other| old_value(context, other, &found.field));
    let record = match context.nodes.above(found.id).1 {
        AstKind::AssignmentExpression(assignment) => match &assignment.left {
            AssignmentTarget::StaticMemberExpression(member) => match member.object.without_parentheses() {
                Expression::Identifier(record) => Some(record.name.as_str()),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    };
    if empty == Empty::Text && record.is_some_and(|record| moves_with(context, record, found.span)) {
        return;
    }
    if !old && is_nothing(last, empty) {
        return;
    }
    let literal = matches!(
        last.without_parentheses(),
        Expression::NumericLiteral(_) | Expression::StringLiteral(_) | Expression::BooleanLiteral(_)
    );
    if !old && !literal {
        return;
    }
    let result = if old {
        "keeps the old value".to_string()
    } else {
        format!("uses `{}`", context.text(last))
    };
    let mut chain = vec![tested];
    chain.extend(found.rest.iter().map(|other| context.text(other)));
    let message = message::replaced(found.written, empty, &result, &chain, converted);
    rows.entry(found.span.start).or_insert(message);
}
