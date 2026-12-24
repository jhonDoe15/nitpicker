//! Conditions that read as a list by nature: ranges over one value, and the body of an `equals` method or a type
//! guard.
use crate::typescript::ParsedFile;
use crate::typescript::tree::Tree;
use oxc_ast::AstKind;
use oxc_ast::ast::{BinaryOperator, Expression, TSType, TSTypeAnnotation, UnaryOperator};
use oxc_span::GetSpan;

const EQUALITY: &str = "equals";

fn is_constant_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && name.chars().all(|each| each.is_ascii_uppercase() || each.is_ascii_digit() || each == '_')
}

fn is_constant(expression: &Expression) -> bool {
    match expression {
        Expression::NumericLiteral(_) | Expression::StringLiteral(_) | Expression::BigIntLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::UnaryExpression(unary) => unary.operator == UnaryOperator::UnaryNegation && is_constant(&unary.argument),
        Expression::Identifier(name) => is_constant_name(&name.name),
        Expression::StaticMemberExpression(member) => is_constant_name(&member.property.name),
        _ => false,
    }
}

/// The text of the value that `operand` compares with a constant.
fn compared<'a>(parsed: &ParsedFile<'a>, operand: &Expression) -> Option<&'a str> {
    let Expression::BinaryExpression(comparison) = operand else { return None };
    let compares = matches!(
        comparison.operator,
        BinaryOperator::LessThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::LessEqualThan
            | BinaryOperator::GreaterEqualThan
            | BinaryOperator::Equality
            | BinaryOperator::StrictEquality
            | BinaryOperator::Inequality
            | BinaryOperator::StrictInequality
    );
    let value = match (is_constant(&comparison.left), is_constant(&comparison.right)) {
        (false, true) => &comparison.left,
        (true, false) => &comparison.right,
        _ => return None,
    };
    let span = value.span();
    compares.then(|| parsed.slice(span.start, span.end))
}

pub fn is_range_of_one_value(parsed: &ParsedFile, operands: &[&Expression]) -> bool {
    let first = operands.first().and_then(|operand| compared(parsed, operand));
    first.is_some() && operands.iter().all(|operand| compared(parsed, operand) == first)
}

fn guards_a_type(written: Option<&TSTypeAnnotation>) -> bool {
    written.is_some_and(|written| matches!(written.type_annotation, TSType::TSTypePredicate(_)))
}

pub fn in_a_list_of_checks(tree: &Tree, index: u32) -> bool {
    std::iter::successors(tree.parent(index), |at| tree.parent(*at)).any(|at| match tree.kind(at) {
        AstKind::Function(function) => {
            guards_a_type(function.return_type.as_deref()) || function.id.as_ref().is_some_and(|id| id.name == EQUALITY)
        }
        AstKind::ArrowFunctionExpression(arrow) => guards_a_type(arrow.return_type.as_deref()),
        AstKind::MethodDefinition(method) => method.key.static_name().is_some_and(|name| name == EQUALITY),
        AstKind::ObjectProperty(property) => property.key.static_name().is_some_and(|name| name == EQUALITY),
        AstKind::PropertyDefinition(property) => property.key.static_name().is_some_and(|name| name == EQUALITY),
        AstKind::VariableDeclarator(declarator) => declarator.id.get_identifier_name().is_some_and(|name| name == EQUALITY),
        _ => false,
    })
}
