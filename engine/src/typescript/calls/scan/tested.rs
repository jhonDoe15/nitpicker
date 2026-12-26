//! Whether a body branches on a parameter, so that a value every caller gives removes code (#5045).
use crate::typescript::calls::sites::Site;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

/// A value written out, which a comparison with the parameter folds against.
fn fixed(value: &Expression) -> bool {
    match value.get_inner_expression() {
        Expression::StringLiteral(_) | Expression::NumericLiteral(_) | Expression::BooleanLiteral(_) => true,
        Expression::NullLiteral(_) => true,
        Expression::Identifier(it) => it.name == "undefined",
        _ => false,
    }
}

/// Whether the value at `node` decides which code runs, through `!`, comparisons with a written value and `&&`/`||`.
fn branches(site: &Site, node: NodeId) -> bool {
    let (child, parent) = site.up(node);
    let span = site.kind(child).span();
    match site.kind(parent) {
        AstKind::IfStatement(it) => it.test.span() == span,
        AstKind::ConditionalExpression(it) => it.test.span() == span,
        AstKind::SwitchStatement(it) => it.discriminant.span() == span,
        AstKind::UnaryExpression(it) => it.operator.is_not() && branches(site, parent),
        AstKind::BinaryExpression(it) => {
            let other = if it.left.span() == span { &it.right } else { &it.left };
            it.operator.is_equality() && fixed(other) && branches(site, parent)
        }
        AstKind::LogicalExpression(it) => it.left.span() == span || branches(site, parent),
        _ => false,
    }
}

pub(super) fn tested(site: &Site, pattern: &BindingPattern) -> bool {
    let BindingPattern::BindingIdentifier(id) = pattern else {
        return false;
    };
    let Some(symbol) = id.symbol_id.get() else { return false };
    let mut references = site.semantic.symbol_references(symbol);
    if references.any(oxc_semantic::Reference::is_write) {
        return false;
    }
    site.semantic
        .symbol_references(symbol)
        .any(|reference| branches(site, reference.node_id()))
}
