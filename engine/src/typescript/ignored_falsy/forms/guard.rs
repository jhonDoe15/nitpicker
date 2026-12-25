use super::{Rows, Value};
use crate::typescript::ignored_falsy::destination::{self, Target};
use crate::typescript::ignored_falsy::field::shapes::key_name;
use crate::typescript::ignored_falsy::field::{Empty, Use};
use crate::typescript::ignored_falsy::{Context, message};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression, IfStatement, ObjectPropertyKind, SpreadElement, Statement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, LogicalOperator, UnaryOperator};

const NO_FILTERS: [&str; 7] = ["orderBy", "sort", "order", "select", "include", "$push", "$addToSet"];

pub fn operands<'b>(test: &'b Expression<'b>, joined: LogicalOperator, into: &mut Vec<&'b Expression<'b>>) {
    match test.without_parentheses() {
        Expression::LogicalExpression(logical) if logical.operator == joined => {
            operands(&logical.left, joined, into);
            operands(&logical.right, joined, into);
        }
        other => into.push(other),
    }
}

fn untwice<'b>(expression: &'b Expression<'b>) -> &'b Expression<'b> {
    if let Expression::UnaryExpression(outer) = expression.without_parentheses()
        && outer.operator == UnaryOperator::LogicalNot
        && let Expression::UnaryExpression(inner) = outer.argument.without_parentheses()
        && inner.operator == UnaryOperator::LogicalNot
    {
        return inner.argument.without_parentheses();
    }
    expression.without_parentheses()
}

fn narrows<'b>(context: &Context<'_, 'b>, other: &Expression, value: &str) -> bool {
    let Expression::BinaryExpression(binary) = other.without_parentheses() else {
        return false;
    };
    let about = context.text(&binary.left) == value || context.text(&binary.right) == value;
    let zero = [&binary.left, &binary.right]
        .iter()
        .any(|side| matches!(side.without_parentheses(), Expression::NumericLiteral(n) if n.value == 0.0));
    about && (binary.operator.is_compare() || binary.operator == BinaryOperator::StrictInequality && zero)
}

pub fn tested<'b>(context: &Context<'_, 'b>, test: &'b Expression<'b>) -> Vec<Value<'b>> {
    let mut all = Vec::new();
    operands(test, LogicalOperator::And, &mut all);
    let values = all.iter().filter_map(|operand| context.value(untwice(operand)));
    values
        .filter(|value| {
            let written = context.text(value.expression);
            !all.iter().any(|other| narrows(context, other, written)) && !compared_with_nothing(context, value)
        })
        .collect()
}

pub fn emptied<'b>(nodes: &Nodes<'b>) -> Vec<(Span, &'b str)> {
    let mut found = Vec::new();
    for node in nodes.semantic.nodes().iter() {
        let AstKind::BinaryExpression(binary) = node.kind() else {
            continue;
        };
        let empty = |side: &Expression| match side.without_parentheses() {
            Expression::NumericLiteral(found) => found.value == 0.0,
            Expression::BooleanLiteral(found) => !found.value,
            Expression::StringLiteral(found) => found.value.as_str() == Some(""),
            _ => false,
        };
        let region = nodes
            .function(node.id())
            .map(|id| nodes.semantic.nodes().kind(id).span());
        let (Some(region), true) = (region, binary.operator.is_equality()) else {
            continue;
        };
        for (side, other) in [(&binary.left, &binary.right), (&binary.right, &binary.left)] {
            if empty(other) {
                found.push((region, nodes.text(side.span())));
            }
        }
    }
    found
}

fn compared_with_nothing(context: &Context, value: &Value) -> bool {
    let written = context.text(value.expression);
    let at = value.expression.span().start;
    context
        .emptied
        .iter()
        .any(|(region, text)| region.start <= at && at < region.end && *text == written)
}

struct Saved<'b, 'f> {
    record: &'b str,
    field: String,
    target: Target<'f>,
    value: &'b Expression<'b>,
}

fn statements<'b>(statement: &'b Statement<'b>) -> Vec<&'b Statement<'b>> {
    match statement {
        Statement::BlockStatement(block) => block.body.iter().collect(),
        other => vec![other],
    }
}

fn assigned<'b, 'f>(context: &'f Context<'_, 'b>, statement: &'b Statement<'b>) -> Option<Saved<'b, 'f>> {
    let Statement::ExpressionStatement(found) = statement else {
        return None;
    };
    let Expression::AssignmentExpression(assignment) = &found.expression else {
        return None;
    };
    if assignment.operator != AssignmentOperator::Assign {
        return None;
    }
    let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
        return None;
    };
    let Expression::Identifier(record) = member.object.without_parentheses() else {
        return None;
    };
    let target = destination::of_record(context.nodes, &context.fields, record, 0)?;
    let field = member.property.name.to_string();
    Some(Saved {
        record: record.name.as_str(),
        field,
        target,
        value: &assignment.right,
    })
}

fn literal<'b>(context: &Context<'_, 'b>, expression: &Expression) -> Option<&'b str> {
    match expression.without_parentheses() {
        Expression::NumericLiteral(_) | Expression::StringLiteral(_) | Expression::BooleanLiteral(_) => {
            Some(context.nodes.text(expression.span()))
        }
        _ => None,
    }
}

fn is_empty_value(written: &str, empty: Empty) -> bool {
    match empty {
        Empty::Zero => written == "0",
        Empty::False => written == "false",
        Empty::Text => written == "''" || written == "\"\"",
    }
}

pub fn statement<'b>(context: &Context<'_, 'b>, rows: &mut Rows, found: &'b IfStatement<'b>) {
    let body = statements(&found.consequent);
    for value in tested(context, &found.test) {
        let written = context.text(value.expression);
        let Some(saved) = body
            .iter()
            .filter_map(|statement| assigned(context, statement))
            .find(|saved| context.text(saved.value) == written)
        else {
            continue;
        };
        let usage = saved.target.usage;
        let Some(empty) = context.empty(&value, &saved.field, saved.target.shape, usage) else {
            continue;
        };
        if empty == Empty::Text && moves_with(context, saved.record, found.span) {
            continue;
        }
        let otherwise = found.alternate.as_ref().map(|alternate| {
            let branch = statements(alternate);
            let set = branch.iter().find_map(|statement| assigned(context, statement));
            set.and_then(|set| literal(context, set.value))
        });
        let instead = match otherwise {
            Some(Some(other)) if !is_empty_value(other, empty) && other != "null" => Some(other),
            Some(_) => continue,
            None => None,
        };
        let default = saved
            .target
            .shape
            .and_then(|shape| shape.get(&saved.field)?.default.as_deref());
        let differs = default.is_some_and(|default| !is_empty_value(default, empty) && default != "0");
        if saved.target.new && instead.is_none() && !differs {
            continue;
        }
        let message = if usage == Use::Search {
            message::searched(written, empty)
        } else {
            message::skipped(written, empty, body.len() > 1, instead)
        };
        rows.entry(value.expression.span().start).or_insert(message);
    }
}

fn names_a_status(name: &str) -> bool {
    words(name)
        .last()
        .is_some_and(|last| last == "status" || last == "state")
}

fn is_fixed(value: &Expression) -> bool {
    match value.without_parentheses() {
        Expression::StringLiteral(_) => true,
        Expression::StaticMemberExpression(member) => matches!(&member.object,
            Expression::Identifier(owner) if owner.name.starts_with(|c: char| c.is_ascii_uppercase())),
        _ => false,
    }
}

pub fn moves_with(context: &Context, record: &str, at: Span) -> bool {
    context.nodes.semantic.nodes().iter().any(|node| {
        let AstKind::AssignmentExpression(assignment) = node.kind() else {
            return false;
        };
        let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
            return false;
        };
        let same = matches!(&member.object, Expression::Identifier(owner) if owner.name == record);
        same && names_a_status(&member.property.name)
            && is_fixed(&assignment.right)
            && context
                .nodes
                .semantic
                .nodes()
                .ancestor_kinds(node.id())
                .find_map(|above| match above {
                    AstKind::BlockStatement(block) => Some(block.span),
                    AstKind::FunctionBody(body) => Some(body.span),
                    _ => None,
                })
                .is_some_and(|block| block.contains_inclusive(at))
    })
}

fn sets_a_status(around: AstKind) -> bool {
    let AstKind::ObjectExpression(object) = around else {
        return false;
    };
    object.properties.iter().any(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => {
            key_name(&property.key).is_some_and(|key| names_a_status(&key)) && is_fixed(&property.value)
        }
        ObjectPropertyKind::SpreadProperty(_) => false,
    })
}

pub fn spread<'b>(context: &Context<'_, 'b>, rows: &mut Rows, id: NodeId, spread: &'b SpreadElement<'b>) {
    let (test, object) = match spread.argument.without_parentheses() {
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
            (&logical.left, &logical.right)
        }
        Expression::ConditionalExpression(conditional) => {
            let empty = matches!(conditional.alternate.without_parentheses(), Expression::ObjectExpression(other)
                if other.properties.is_empty());
            if !empty {
                return;
            }
            (&conditional.test, &conditional.consequent)
        }
        _ => return,
    };
    let Expression::ObjectExpression(object) = object.without_parentheses() else {
        return;
    };
    let sorts = context.nodes.semantic.nodes().ancestor_kinds(id).any(|kind| {
        matches!(kind, AstKind::ObjectProperty(property)
            if key_name(&property.key).is_some_and(|key| NO_FILTERS.contains(&&*key)))
    });
    if sorts {
        return;
    }
    let moves = sets_a_status(context.nodes.above(id).1);
    for value in tested(context, test) {
        let written = context.text(value.expression);
        let field = object.properties.iter().find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) if context.text(&property.value) == written => {
                key_name(&property.key)
            }
            _ => None,
        });
        let Some(field) = field else { continue };
        let Some(target) = destination::of_object(context.nodes, &context.fields, id, 0) else {
            continue;
        };
        let Some(empty) = context.empty(&value, &field, target.shape, target.usage) else {
            continue;
        };
        if moves && empty == Empty::Text {
            continue;
        }
        let default = target.shape.and_then(|shape| shape.get(&field)?.default.as_deref());
        if target.new && !default.is_some_and(|default| !is_empty_value(default, empty) && default != "0") {
            continue;
        }
        let message = if target.usage == Use::Search {
            message::searched(written, empty)
        } else {
            message::skipped(written, empty, false, None)
        };
        rows.entry(value.expression.span().start).or_insert(message);
    }
}
