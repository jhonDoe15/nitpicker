use super::{Context, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Statement};
use crate::typescript::support::nodes::Nodes;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::BinaryOperator;

const SIGNS: [&str; 9] =
    [": 0", " = 0", " === 0", " !== 0", " >= 0", " < 0", " ?? 0", "?: number = 0", ": number = 0"];

fn continues(next: char) -> bool {
    next.is_alphanumeric() || next == '_' || next == '.'
}

fn states(source: &str, name: &str, sign: &str) -> bool {
    let written = format!("{name}{sign}");
    source.match_indices(&written).any(|(at, found)| {
        let joined = source[..at].chars().next_back().is_some_and(|before| before.is_alphanumeric() || before == '_');
        !joined && !source[at + found.len()..].starts_with(continues)
    })
}

const ROLES: [&str; 7] = ["company", "salary", "department", "employee", "jobtitle", "team", "player"];

fn number(expression: &Expression) -> Option<f64> {
    match expression.without_parentheses() {
        Expression::NumericLiteral(found) => Some(found.value),
        _ => None,
    }
}

fn leaves(statement: &Statement) -> bool {
    match statement {
        Statement::BlockStatement(block) => block.body.last().is_some_and(leaves),
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        _ => false,
    }
}

impl Context<'_, '_> {
    pub fn is_used_as_a_string(&self, value: &Value) -> bool {
        let source = self.nodes.semantic.source_text();
        let written = self.text(value.expression);
        let signs = [
            format!("{written}.replace("),
            format!("{written}.split("),
            format!(".{}.replace(", value.name),
            format!("hash({written})"),
            format!("code: {written} "),
            format!("/' + {written})"),
        ];
        signs.iter().any(|sign| source.contains(sign.as_str()))
    }

    pub fn is_a_role(&self, field: &str) -> bool {
        field == "position" && {
            let source = self.nodes.semantic.source_text().to_ascii_lowercase();
            ROLES.iter().any(|sign| source.contains(sign))
        }
    }

    pub fn is_shown_as_zero(&self, names: &[&str]) -> bool {
        let source = self.nodes.semantic.source_text();
        names.iter().any(|name| SIGNS.iter().any(|sign| states(source, name, sign)))
    }

    pub fn is_refused_before(&self, value: &Value) -> bool {
        let written = self.text(value.expression);
        let at = value.expression.span().start;
        self.zero_refused.iter().any(|(after, text)| after.start <= at && at < after.end && *text == written)
    }
}

fn leaves_out_zero<'b>(nodes: &Nodes<'b>, test: &Expression, into: &mut Vec<&'b str>) {
    match test.without_parentheses() {
        Expression::LogicalExpression(logical) => {
            leaves_out_zero(nodes, &logical.left, into);
            leaves_out_zero(nodes, &logical.right, into);
        }
        Expression::BinaryExpression(binary) => {
            let limit = number(&binary.right);
            if binary.operator == BinaryOperator::LessEqualThan && limit == Some(0.0)
                || binary.operator == BinaryOperator::LessThan && limit == Some(1.0)
            {
                into.push(nodes.text(binary.left.span()));
            }
        }
        _ => {}
    }
}

pub fn zero_refused<'b>(nodes: &Nodes<'b>) -> Vec<(Span, &'b str)> {
    let mut found = Vec::new();
    for node in nodes.semantic.nodes().iter() {
        let AstKind::IfStatement(check) = node.kind() else { continue };
        if !leaves(&check.consequent) {
            continue;
        }
        let Some(function) = nodes.function(node.id()) else { continue };
        let region = nodes.semantic.nodes().kind(function).span();
        let mut texts = Vec::new();
        leaves_out_zero(nodes, &check.test, &mut texts);
        found.extend(texts.into_iter().map(|text| (Span::new(check.span.end, region.end), text)));
    }
    found
}
