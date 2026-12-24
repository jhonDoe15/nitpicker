use super::Rows;
use crate::typescript::ignored_falsy::field::Use;
use crate::typescript::ignored_falsy::origin::Sent;
use crate::typescript::ignored_falsy::{Context, message};
use oxc_ast::ast::{Expression, IfStatement, Statement};
use oxc_span::GetSpan;
use oxc_syntax::operator::{LogicalOperator, UnaryOperator};

fn operands<'b>(test: &'b Expression<'b>, into: &mut Vec<&'b Expression<'b>>) {
    match test.without_parentheses() {
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::Or => {
            operands(&logical.left, into);
            operands(&logical.right, into);
        }
        other => into.push(other),
    }
}

fn refuses(context: &Context, statement: &Statement) -> bool {
    let last = match statement {
        Statement::BlockStatement(block) => block.body.last(),
        other => Some(other),
    };
    match last {
        Some(Statement::ThrowStatement(found)) => {
            let text = context.text(&found.argument);
            !["Forbidden", "Unauthorized", "NotFound", "403", "401", "404"].iter().any(|sign| text.contains(sign))
        }
        Some(Statement::ReturnStatement(found)) => {
            let text = found.argument.as_ref().map(|argument| context.text(argument)).unwrap_or_default();
            text.contains("400") || text.contains("422") || text.contains("BadRequest")
        }
        _ => false,
    }
}

pub fn statement<'b>(context: &Context<'_, 'b>, rows: &mut Rows, found: &'b IfStatement<'b>) {
    if !refuses(context, &found.consequent) {
        return;
    }
    let mut all = Vec::new();
    operands(&found.test, &mut all);
    for operand in &all {
        let Expression::UnaryExpression(not) = operand else { continue };
        if not.operator != UnaryOperator::LogicalNot {
            continue;
        }
        let Some(value) = context.value(not.argument.without_parentheses()) else { continue };
        if !matches!(value.origin.sent, Sent::Body) {
            continue;
        }
        let Some(empty) = context.empty(&value, value.name, None, Use::Refusal) else { continue };
        let message = message::refused(context.text(value.expression), empty);
        rows.entry(operand.span().start).or_insert(message);
    }
}
